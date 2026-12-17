//! Shared CPU inference for the pinned GigaAM v4 streaming export.
use ort::{
    session::{Session, SessionInputValue},
    value::{DynValue, Tensor},
};
use rustfft::{FftPlanner, num_complex::Complex};
use sha2::{Digest, Sha256};
use std::{f64::consts::TAU, fs, io::Read, path::Path};
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn checked(path: &Path, len: u64, hash: &str) -> Result<Vec<u8>> {
    let file = fs::File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut data = Vec::new();
    file.take(len + 1).read_to_end(&mut data)?;
    if data.len() as u64 != len || format!("{:X}", Sha256::digest(&data)) != hash {
        return Err(format!("invalid size or SHA-256 for {}", path.display()).into());
    }
    Ok(data)
}

fn session(env: &ort::environment::Environment, bytes: &[u8]) -> Result<Session> {
    Ok(Session::builder(env)?
        .with_intra_threads(4)?
        .with_inter_threads(1)?
        .with_config_entry("session.intra_op.allow_spinning", "0")?
        .commit_from_memory(bytes)?)
}

// The pinned graphs return updated caches in input order after their data outputs.
fn run(
    s: &mut Session,
    mut args: Vec<DynValue>,
    state: &mut Vec<DynValue>,
    outputs: usize,
) -> Result<Vec<DynValue>> {
    args.append(state);
    let inputs: Vec<SessionInputValue> = args.into_iter().map(Into::into).collect();
    let mut values: Vec<_> = s
        .run(inputs.as_slice())?
        .into_iter()
        .map(|(_, v)| v)
        .collect();
    *state = values.split_off(outputs);
    Ok(values)
}

fn zeros(s: &Session, skip: usize) -> Result<Vec<DynValue>> {
    s.inputs()[skip..]
        .iter()
        .map(|input| {
            let shape = input.dtype().tensor_shape().ok_or("not a tensor")?;
            let n = shape.num_elements();
            Ok(
                if input.dtype().tensor_type() == Some(ort::value::TensorElementType::Int64) {
                    Tensor::from_array((shape.to_vec(), vec![0i64; n]))?.into_dyn()
                } else {
                    Tensor::from_array((shape.to_vec(), vec![0f32; n]))?.into_dyn()
                },
            )
        })
        .collect()
}

fn scalar(n: i64) -> Result<DynValue> {
    Ok(Tensor::from_array(([1], vec![n]))?.into_dyn())
}

pub struct Recognizer {
    front: Session,
    step: Session,
    decoder: Session,
    joint: Session,
    pieces: Vec<String>,
}

impl Recognizer {
    pub fn load(dir: &Path, dll: &Path) -> Result<Self> {
        let tokens = checked(
            &dir.join("pieces.txt"),
            5961,
            "73B3F2E0D0ECA5D15CF153D5611108AC8F3552926C2C58DF16679EC6829A2C3D",
        )?;
        let pieces = std::str::from_utf8(&tokens)?
            .lines()
            .map(String::from)
            .collect();
        let front = checked(
            &dir.join("frontend.onnx"),
            3228802,
            "5FD2B06F0A83B1206D88B2A32C5785BCDF261005CC176AA65B74C4D94CA3AC84",
        )?;
        let decoder = checked(
            &dir.join("decoder.onnx"),
            4599970,
            "087EA392F825547ECC707E37F091D31AB211EC3CA2EE23DD86298D07621D4545",
        )?;
        let joint = checked(
            &dir.join("joint.onnx"),
            2712938,
            "4964B0A350F35C78DA1D100705B83FE05DFDF95E8535B970192985385F366ED7",
        )?;
        let step = checked(
            &dir.join("step.onnx"),
            240140760,
            "EDBF6DEA84CDF5FC769026DB8EA2ED9CDB095C30B06D9543576D8E7B28596D30",
        )?;
        let dll = dll
            .canonicalize()
            .map_err(|e| format!("{}: {e}", dll.display()))?;
        checked(
            &dll,
            22668640,
            "443C0065FCDBA17618DDEF05050308F4B471893C5C7DA0337D6957C9073AD8A7",
        )?;
        let env = ort::init_from(dll)?.with_telemetry(false).build()?;
        Ok(Self {
            front: session(&env, &front)?,
            decoder: session(&env, &decoder)?,
            joint: session(&env, &joint)?,
            step: session(&env, &step)?,
            pieces,
        })
    }

    fn predict(&mut self, token: usize, h: &mut Vec<DynValue>) -> Result<Vec<f32>> {
        let input = Tensor::from_array(([1, 1], vec![token as i64]))?.into_dyn();
        let y = run(&mut self.decoder, vec![input], h, 1)?;
        Ok(y[0].try_extract_tensor::<f32>()?.1.to_vec())
    }

    pub fn stream(&mut self) -> Result<Stream> {
        let mut h = vec![];
        for _ in 0..2 {
            h.push(Tensor::from_array(([1, 1, 320], vec![0f32; 320]))?.into_dyn());
        }
        Ok(Stream {
            pred: self.predict(BLANK, &mut h)?,
            f: zeros(&self.front, 2)?,
            s: zeros(&self.step, 3)?,
            h,
            features: Features::new(),
            audio: [0.; 2720],
            filled: 0,
            started: false,
            spaces: String::new(),
        })
    }

    fn chunk(&mut self, st: &mut Stream, text: &mut String) -> Result<()> {
        let mel = st.features.compute(&st.audio);
        st.audio.copy_within(2560.., 0);
        st.filled = 160;
        let mut input = run(
            &mut self.front,
            vec![
                Tensor::from_array(([1, 64, 16], mel))?.into_dyn(),
                scalar(16)?,
            ],
            &mut st.f,
            2,
        )?;
        input.push(scalar(4)?);
        let encoded = run(&mut self.step, input, &mut st.s, 2)?;
        let (shape, x) = encoded[0].try_extract_tensor::<f32>()?;
        let frames = shape[2] as usize;
        let valid = encoded[1].try_extract_tensor::<i64>()?.1[0] as usize;
        for i in 0..valid {
            let slice: Vec<_> = x.chunks_exact(frames).map(|row| row[i]).collect();
            for _ in 0..10 {
                let scores = self.joint.run(ort::inputs![
                    Tensor::from_array(([1, 768, 1], slice.clone()))?,
                    Tensor::from_array(([1, 320, 1], st.pred.clone()))?
                ])?;
                let logits = scores[0].try_extract_tensor::<f32>()?.1;
                let token = (1..logits.len())
                    .fold(0, |best, j| if logits[j] > logits[best] { j } else { best });
                drop(scores);
                if token == BLANK {
                    break;
                }
                text.push_str(&self.pieces[token]);
                st.pred = self.predict(token, &mut st.h)?;
            }
        }

        Ok(())
    }

    /// Returns the newly decoded suffix, preserving spaces across chunk boundaries.
    pub fn advance(&mut self, st: &mut Stream, pcm: &[u8]) -> Result<String> {
        let (samples, tail) = pcm.as_chunks::<2>();
        if !tail.is_empty() {
            return Err("incomplete PCM16 sample".into());
        }
        let mut delta = String::new();
        for &b in samples {
            st.audio[st.filled] = i16::from_le_bytes(b) as f64 / 32768.;
            st.filled += 1;
            if st.filled == 2720 {
                self.chunk(st, &mut delta)?;
            }
        }
        Ok(st.render(delta))
    }

    /// Consume ownership so a second drain or a subsequent advance is impossible.
    pub fn finish(&mut self, mut st: Stream) -> Result<String> {
        let mut delta = String::new();
        // Each processed block removed exactly 2560 samples. Preserve the probe's
        // ceil(total / 2560) + 5 block count including the last overlap.
        for _ in 0..st.filled.div_ceil(2560) + 5 {
            st.audio[st.filled..].fill(0.);
            self.chunk(&mut st, &mut delta)?;
        }
        Ok(st.render(delta))
    }

    pub fn decode(&mut self, pcm: &mut impl Read, samples: u64, paced: bool) -> Result<String> {
        let mut st = self.stream()?;
        let mut text = String::new();
        let mut consumed = 0;
        let start = std::time::Instant::now();
        let mut bytes = [0u8; 5440];
        while consumed < samples {
            let n = (samples - consumed).min((2720 - st.filled) as u64);
            let buf = &mut bytes[..2 * n as usize];
            pcm.read_exact(buf)?;
            consumed += n;
            if paced {
                std::thread::sleep(
                    std::time::Duration::from_nanos(consumed * 62500)
                        .saturating_sub(start.elapsed()),
                );
            }
            text.push_str(&self.advance(&mut st, buf)?);
        }
        text.push_str(&self.finish(st)?);
        Ok(text)
    }
}
const BLANK: usize = 1024;
pub struct Stream {
    f: Vec<DynValue>,
    s: Vec<DynValue>,
    h: Vec<DynValue>,
    pred: Vec<f32>,
    features: Features,
    audio: [f64; 2720],
    filled: usize,
    started: bool,
    spaces: String,
}
impl Stream {
    fn render(&mut self, delta: String) -> String {
        if delta.is_empty() {
            return delta;
        }
        let mut out = String::new();
        for ch in delta.replace('▁', " ").chars() {
            if ch.is_whitespace() {
                if self.started {
                    self.spaces.push(ch);
                }
            } else {
                out.push_str(&self.spaces);
                self.spaces.clear();
                out.push(ch);
                self.started = true;
            }
        }
        out
    }
}

struct Features {
    fft: std::sync::Arc<dyn rustfft::Fft<f64>>,
    window: [f64; 320],
    filters: Vec<Vec<(usize, f64)>>,
}
impl Features {
    fn new() -> Self {
        let hz: Vec<_> = (0..66)
            .map(|i| 700. * ((1. + 8000. / 700_f64).powf(i as f64 / 65.) - 1.))
            .collect();
        let filters = hz
            .windows(3)
            .map(|a| {
                (0..161)
                    .filter_map(|k| {
                        let f = k as f64 * 50.;
                        let w = ((f - a[0]) / (a[1] - a[0])).min((a[2] - f) / (a[2] - a[1]));
                        (w > 0.).then_some((k, w))
                    })
                    .collect()
            })
            .collect();
        Self {
            fft: FftPlanner::new().plan_fft_forward(320),
            window: std::array::from_fn(|i| 0.5 - 0.5 * (TAU * i as f64 / 320.).cos()),
            filters,
        }
    }
    fn compute(&mut self, x: &[f64; 2720]) -> Vec<f32> {
        let mut out = vec![0.; 64 * 16];
        for t in 0..16 {
            let mut frame: [Complex<f64>; 320] =
                std::array::from_fn(|i| Complex::new(x[t * 160 + i] * self.window[i], 0.));
            self.fft.process(&mut frame);
            for (bin, weights) in self.filters.iter().enumerate() {
                let e: f64 = weights.iter().map(|&(i, w)| frame[i].norm_sqr() * w).sum();
                out[bin * 16 + t] = e.clamp(1e-9, 1e9).ln() as f32;
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn spectral_silence_and_finite_energy() {
        let mut f = Features::new();
        let silence = f.compute(&[0.; 2720]);
        assert_eq!(silence, vec![1e-9f64.ln() as f32; 1024]);
        let tone = f.compute(&std::array::from_fn(|i| (TAU * i as f64 / 16.).sin()));
        assert!(tone.iter().all(|v| v.is_finite()));
        assert!(tone.iter().any(|&v| v > 5.));
        for frame in tone.as_chunks::<16>().0 {
            assert!(frame.iter().all(|v| (*v - frame[0]).abs() < 0.001));
        }
    }
    #[test]
    fn reject_wrong_hash_even_at_expected_size() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml");
        let n = fs::metadata(&path).unwrap().len();
        assert!(checked(&path, n, &"0".repeat(64)).is_err());
        assert!(checked(&path, n - 1, "").is_err());
    }
}
