//! A failed session cannot resume or report successful completion.
use super::Result;
use std::{
    fs::File,
    io::{self, BufReader, Read},
    time::Instant,
};
use syllark_core::{FRAME, Packet, Timeline, Transcript};
use syllark_giga::{Recognizer, Stream};

struct Channel {
    input: BufReader<File>,
    stream: Option<Stream>,
    transcript: Transcript,
    evidence: super::evidence::Evidence,
}

struct Coverage {
    cursor: [u64; 2],
    stop: [u64; 2],
    watermark: u64,
}

impl Coverage {
    fn new(offsets: [u64; 2], lengths: [u64; 2]) -> Result<Self> {
        let mut stop = offsets;
        for (i, len) in lengths.into_iter().enumerate() {
            stop[i] = offsets[i].checked_add(len).ok_or("offset overflow")?;
            if len == 0 || stop[i] > u64::MAX / 62_500 {
                return Err("invalid sample range".into());
            }
        }
        Ok(Self {
            cursor: offsets,
            stop,
            watermark: 0,
        })
    }

    fn accept(&mut self, p: &Packet) -> Result<()> {
        let t = p.track;
        if t >= 2
            || p.start != self.cursor[t]
            || p.start >= self.stop[t]
            || p.end != (p.start + FRAME).min(self.stop[t])
            || p.end < self.watermark
            || p.due.as_nanos() != u128::from(p.end) * 62_500
            || p.last != (p.end == self.stop[t])
        {
            return Err("invalid packet sequence".into());
        }
        self.cursor[t] = p.end;
        self.watermark = p.end;
        Ok(())
    }
    fn finish(self) -> Result<()> {
        if self.cursor != self.stop {
            return Err("incomplete audio".into());
        }
        Ok(())
    }
}

pub(super) struct Session {
    channels: [Channel; 2],
    model: Option<Recognizer>,
    coverage: Coverage,
}

impl Session {
    pub(super) fn new(
        inputs: [BufReader<File>; 2],
        offsets: [u64; 2],
        lengths: [u64; 2],
        mut model: Option<Recognizer>,
    ) -> Result<Self> {
        let mut init = |input, offset| -> Result<Channel> {
            Ok(Channel {
                input,
                stream: model.as_mut().map(Recognizer::stream).transpose()?,
                transcript: Transcript::new(offset),
                evidence: super::evidence::Evidence::new(offset),
            })
        };
        let [call, mic] = inputs;
        Ok(Self {
            channels: [init(call, offsets[0])?, init(mic, offsets[1])?],
            model,
            coverage: Coverage::new(offsets, lengths)?,
        })
    }

    pub(super) fn run(
        mut self,
        timeline: Timeline,
        origin: Instant,
        mut emit: impl FnMut(&str, &str) -> io::Result<()>,
    ) -> Result<()> {
        let mut buf = [0; FRAME as usize * 2];
        for p in timeline {
            self.coverage.accept(&p)?;
            let channel = &mut self.channels[p.track];
            let samples = &mut buf[..(p.end - p.start) as usize * 2];
            channel.input.read_exact(samples)?;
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

            if let Some(model) = &mut self.model {
                let slot = &mut channel.stream;
                let t = &mut channel.transcript;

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
                            p.track,
                            v.fragment,
                            v.revision,
                            v.start,
                            v.end,
                            v.stable_bytes,
                            v.reason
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
                let events = t.append(p.end, &delta)?;
                channel.evidence.check(p.end, &delta, &events, false)?;
                for v in events {
                    publish(v)?;
                }
                if p.last {
                    let suffix = model.finish(slot.take().ok_or("duplicate EOF")?)?;
                    let last = t.drain(p.end, &suffix)?;
                    channel
                        .evidence
                        .check(p.end, &suffix, last.as_slice(), true)?;
                    if let Some(v) = last {
                        publish(v)?;
                    }
                }
            }
            if p.last {
                emit("TrackEnded", &format!(r#","track":{}"#, p.track))?;
            }
        }

        self.coverage.finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn coverage_matches_independent_partition() {
        let limit = u64::MAX / 62_500;
        for a in [0, 1, 319, 320, 321, limit - 641] {
            for b in [0, 1, 320, 639, limit - 641] {
                for x in [1, 319, 320, 321, 640, 641] {
                    for y in [1, 319, 320, 321, 640, 641] {
                        let mut c = Coverage::new([a, b], [x, y]).unwrap();
                        let mut sums = [0, 0];
                        for p in Timeline::new([a, b], [x, y]).unwrap() {
                            let t = p.track;
                            assert_eq!(p.start, [a, b][t] + sums[t]);
                            sums[t] += p.end - p.start;
                            let other = c.cursor[1 - t];
                            c.accept(&p).unwrap();
                            assert_eq!(c.cursor[1 - t], other);
                            assert!(c.accept(&p).is_err());
                        }
                        assert_eq!(sums, [x, y]);
                        c.finish().unwrap();
                    }
                }
            }
        }
    }
    #[test]
    fn reject_corruption_without_consuming() {
        let mut c = Coverage::new([0, 0], [640, 1]).unwrap();
        let mut it = Timeline::new([0, 0], [640, 1]).unwrap();
        let first = it.next().unwrap();
        let second = it.next().unwrap();
        for fault in 0..6 {
            let mut p = Packet { ..first };
            match fault {
                0 => p.track = 2,
                1 => p.start += 1,
                2 => p.end += 1,
                3 => p.last = false,
                4 => p.due = std::time::Duration::ZERO,
                _ => p.track = 0,
            }
            assert!(c.accept(&p).is_err());
            assert_eq!(c.cursor, [0, 0]);
        }
        c.accept(&second).unwrap();
        assert!(c.accept(&first).is_err());
        assert!(c.finish().is_err());
    }
}
