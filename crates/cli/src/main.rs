use std::{
    env,
    fs::File,
    io::{self, BufReader, Read, Seek, Write},
    time::{Instant, SystemTime, UNIX_EPOCH},
};
use syllark_core::{FRAME, Timeline};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn wav(path: &str) -> Result<(BufReader<File>, u64)> {
    let file = File::open(path)?;
    let len = file.metadata()?.len();
    let mut r = BufReader::new(file);
    let mut head = [0; 12];
    r.read_exact(&mut head)?;
    if &head[..4] != b"RIFF"
        || &head[8..] != b"WAVE"
        || u32::from_le_bytes(head[4..8].try_into()?) as u64 + 8 != len
    {
        return Err("invalid WAV envelope".into());
    }
    let mut format = false;
    let mut data = None;
    while r.stream_position()? < len {
        let mut chunk = [0; 8];
        r.read_exact(&mut chunk)?;
        let size = u32::from_le_bytes(chunk[4..].try_into()?) as u64;
        let pos = r.stream_position()?;
        let next = pos + size + size % 2;
        if next > len {
            return Err("truncated chunk".into());
        }
        match &chunk[..4] {
            b"fmt " => {
                if format || size != 16 {
                    return Err("expected one standard PCM format chunk".into());
                }
                let mut fmt = [0; 16];
                r.read_exact(&mut fmt)?;
                if fmt != [1, 0, 1, 0, 128, 62, 0, 0, 0, 125, 0, 0, 2, 0, 16, 0] {
                    return Err("expected mono PCM16 at 16000 Hz".into());
                }
                format = true;
            }
            b"data" => {
                if !format || data.is_some() || size == 0 || !size.is_multiple_of(2) {
                    return Err("invalid PCM data chunk".into());
                }
                data = Some((pos, size / 2));
            }
            _ => {}
        }
        r.seek(io::SeekFrom::Start(next))?;
    }
    let (pos, count) = data.ok_or("missing data")?;
    r.seek(io::SeekFrom::Start(pos))?;
    Ok((r, count))
}

fn run() -> Result<()> {
    let args: Vec<_> = env::args_os()
        .skip(1)
        .map(|x| x.into_string().map_err(|_| "invalid Unicode"))
        .collect::<std::result::Result<_, _>>()?;
    if matches!(args.len(), 4 | 5)
        && args[0] == "recognize"
        && (args.len() == 4 || args[4] == "--paced")
    {
        let (mut wav, len) = wav(&args[3])?;
        let mut model = syllark_giga::Recognizer::load(args[1].as_ref(), args[2].as_ref())?;
        let text = model.decode(&mut wav, len, args.len() == 5)?;
        writeln!(io::stdout().lock(), "{text}")?;
        return Ok(());
    }
    let streaming = args.first().is_some_and(|s| s == "stream");
    let audio = if streaming && matches!(args.len(), 5 | 7) {
        &args[3..]
    } else if matches!(args.len(), 3 | 5) && args[0] == "replay" {
        &args[1..]
    } else {
        return Err("usage: syllark stream MODEL_DIR DLL CALL.wav MIC.wav [CALL_OFFSET_SAMPLES MIC_OFFSET_SAMPLES]\n       syllark recognize MODEL_DIR DLL INPUT.wav [--paced]\n       syllark replay CALL.wav MIC.wav [CALL_OFFSET_SAMPLES MIC_OFFSET_SAMPLES]".into());
    };
    let offsets = if audio.len() == 4 {
        [audio[2].parse()?, audio[3].parse()?]
    } else {
        [0; 2]
    };
    let (call, n) = wav(&audio[0])?;
    let (mic, m) = wav(&audio[1])?;
    let mut inputs = [call, mic];
    let timeline = Timeline::new(offsets, [n, m])?;
    let mut decoder = if streaming {
        let mut model = syllark_giga::Recognizer::load(args[1].as_ref(), args[2].as_ref())?;
        let streams = [Some(model.stream()?), Some(model.stream()?)];
        Some((model, streams))
    } else {
        None
    };
    let mut transcripts = offsets.map(syllark_core::Transcript::new);
    let mode = if streaming { "stream" } else { "transport" };
    let mut out = io::stdout().lock();
    let session = format!(
        "{}-{}",
        std::process::id(),
        SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos()
    );
    let mut seq = 0_u64;
    let origin = Instant::now();
    let mut emit = |kind: &str, fields: &str| -> io::Result<()> {
        if fields.len() > 65000 {
            return Err(io::Error::other("event too large"));
        }
        seq += 1;
        let us = origin.elapsed().as_micros();
        writeln!(
            out,
            r#"{{"schema":1,"session":"{session}","mode":"{mode}","seq":{seq},"emit_us":{us},"kind":"{kind}"{fields}}}"#
        )?;
        out.flush()
    };
    if streaming {
        emit("Started", "")?;
    }
    let mut buf = [0; FRAME as usize * 2];
    for p in timeline {
        let samples = &mut buf[..(p.end - p.start) as usize * 2];
        inputs[p.track].read_exact(samples)?;
        let hash = samples.iter().fold(0x811c9dc5u32, |h, &b| {
            (h ^ u32::from(b)).wrapping_mul(16777619)
        });
        let fields = format!(
            r#","track":{},"start_sample":{},"end_sample":{},"due_ns":{},"fnv32":{}"#,
            p.track,
            p.start,
            p.end,
            p.due.as_nanos(),
            hash
        );
        while let Some(left) = p.due.checked_sub(origin.elapsed()) {
            std::thread::sleep(left);
        }
        emit("Packet", &fields)?;

        if let Some((model, streams)) = &mut decoder {
            let slot = &mut streams[p.track];
            let t = &mut transcripts[p.track];

            let mut publish = |v: syllark_core::Snapshot| -> Result<()> {
                use syllark_core::Stage;
                let kind = match v.stage {
                    Stage::Partial => "Partial",
                    Stage::Stable => "Stable",
                    Stage::Final => "Final",
                };
                let raw = serde_json::to_string(&v.raw)?;
                let correction = serde_json::to_string(&v.correction_of)?;
                emit(
                    kind,
                    &format!(
                        r#","track":{},"fragment":{},"revision":{},"start_sample":{},"end_sample":{},"raw":{raw},"rendered":{raw},"stable_bytes":{},"reason":"{}","correction_of":{correction}"#,
                        p.track, v.fragment, v.revision, v.start, v.end, v.stable_bytes, v.reason
                    ),
                )?;
                if v.stage == Stage::Final {
                    emit(
                        "Boundary",
                        &format!(
                            r#","track":{},"fragment":{},"end_sample":{},"cause":"{}""#,
                            p.track, v.fragment, v.end, v.reason
                        ),
                    )?;
                }
                Ok(())
            };
            let delta = model.advance(slot.as_mut().ok_or("already ended")?, samples)?;
            for v in t.append(p.end, &delta)? {
                publish(v)?;
            }
            if p.last {
                let suffix = model.finish(slot.take().ok_or("duplicate EOF")?)?;
                if let Some(v) = t.drain(p.end, &suffix)? {
                    publish(v)?;
                }
            }
        }
        if p.last {
            emit("TrackEnded", &format!(r#","track":{}"#, p.track))?;
        }
    }
    emit("Completed", "")?;
    Ok(())
}

fn main() -> std::process::ExitCode {
    if let Err(e) = run() {
        eprintln!("syllark failed: {e}");
        return std::process::ExitCode::FAILURE;
    }
    std::process::ExitCode::SUCCESS
}
