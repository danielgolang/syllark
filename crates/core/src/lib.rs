//! Sample-clock scheduling for two independent mono inputs.
use std::time::Duration;

pub const FRAME: u64 = 320;
const SAMPLE_NS: u64 = 62_500;

#[derive(Debug, PartialEq)]
pub struct Packet {
    pub track: usize,
    pub start: u64,
    pub end: u64,
    pub due: Duration,
    pub last: bool,
}

pub struct Timeline {
    cursor: [u64; 2],
    stop: [u64; 2],
    tie: usize,
}

impl Timeline {
    pub fn new(offsets: [u64; 2], lengths: [u64; 2]) -> Result<Self, &'static str> {
        let mut stop = offsets;
        for i in 0..2 {
            if lengths[i] == 0 {
                return Err("empty track");
            }
            stop[i] = offsets[i]
                .checked_add(lengths[i])
                .ok_or("offset overflow")?;
            if stop[i] > u64::MAX / SAMPLE_NS {
                return Err("duration overflow");
            }
        }
        Ok(Self {
            cursor: offsets,
            stop,
            tie: 0,
        })
    }
}

impl Iterator for Timeline {
    type Item = Packet;
    fn next(&mut self) -> Option<Packet> {
        let mut ends = [u64::MAX; 2];
        for (i, end) in ends.iter_mut().enumerate() {
            if self.cursor[i] < self.stop[i] {
                *end = (self.cursor[i] + FRAME).min(self.stop[i]);
            }
        }
        let track = match ends[0].cmp(&ends[1]) {
            std::cmp::Ordering::Less => 0,
            std::cmp::Ordering::Greater => 1,
            std::cmp::Ordering::Equal if ends[0] == u64::MAX => return None,
            std::cmp::Ordering::Equal => {
                self.tie ^= 1;
                self.tie ^ 1
            }
        };
        let end = ends[track];
        let start = std::mem::replace(&mut self.cursor[track], end);
        Some(Packet {
            track,
            start,
            end,
            due: Duration::from_nanos(end * SAMPLE_NS),
            last: end == self.stop[track],
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    Partial,
    Stable,
    Final,
}

#[derive(Debug, Clone)]
pub struct Snapshot {
    pub fragment: u64,
    pub revision: u64,
    pub start: u64,
    pub end: u64,
    pub raw: String,
    pub stage: Stage,
    pub stable_bytes: usize,
    pub correction_of: Option<u64>,
    pub reason: &'static str,
}

pub struct Transcript {
    current: Snapshot,
    closed: bool,
}

// A following whitespace character must be present in both observations.
// Return a UTF-8 byte index just past the last agreed complete word.
fn agreed(a: &str, b: &str) -> usize {
    let mut last = 0;
    let mut word = false;
    for ((i, x), y) in a.char_indices().zip(b.chars()) {
        if x.is_whitespace() && y.is_whitespace() && word {
            last = i;
        }
        if x != y {
            break;
        }
        word = !x.is_whitespace();
    }
    last
}
impl Transcript {
    pub fn new(offset: u64) -> Self {
        Self {
            current: Snapshot {
                fragment: 1,
                revision: 0,
                start: offset,
                end: offset,
                raw: String::new(),
                stage: Stage::Partial,
                stable_bytes: 0,
                correction_of: None,
                reason: "advance",
            },
            closed: false,
        }
    }
    fn update(
        &mut self,
        end: u64,
        raw: String,
        final_reason: Option<&'static str>,
    ) -> Result<Option<Snapshot>, &'static str> {
        let old = &self.current;
        if self.closed {
            return Err("closed transcript");
        }
        if end < old.end || (end == old.end && final_reason.is_none()) {
            return Err("expected a distinct later observation");
        }
        self.closed = final_reason.is_some();
        if old.revision == 0 && raw.is_empty() {
            self.current.end = end;
            return Ok(None);
        }
        let common = agreed(&old.raw, &raw);
        let preserved =
            common >= old.stable_bytes || (self.closed && raw == old.raw[..old.stable_bytes]);
        let correction_of = (!preserved).then_some(old.revision);
        let stable_bytes = if self.closed { raw.len() } else { common };
        let stage = if self.closed {
            Stage::Final
        } else if stable_bytes > 0 || old.stage == Stage::Stable {
            Stage::Stable
        } else {
            Stage::Partial
        };
        let reason = match (correction_of, final_reason) {
            (Some(_), _) if stable_bytes == 0 => "retraction",
            (Some(_), _) => "correction",
            (_, Some(cause)) => cause,
            _ => "advance",
        };
        self.current = Snapshot {
            fragment: old.fragment,
            revision: old.revision + 1,
            start: old.start,
            end,
            raw,
            stage,
            stable_bytes,
            correction_of,
            reason,
        };
        Ok(Some(self.current.clone()))
    }

    /// Full replacement for decoders capable of revising an earlier hypothesis.
    pub fn observe(&mut self, end: u64, raw: String) -> Result<Option<Snapshot>, &'static str> {
        self.update(end, raw, None)
    }
    pub fn finish(&mut self, end: u64, raw: String) -> Result<Option<Snapshot>, &'static str> {
        self.update(end, raw, Some("eof"))
    }

    /// Adapter for greedy, append-only decoding. Empty buffers are not observations.
    pub fn append(&mut self, end: u64, delta: &str) -> Result<Vec<Snapshot>, &'static str> {
        if self.closed {
            return Err("closed transcript");
        }
        if delta.is_empty() {
            return Ok(vec![]);
        }
        if end <= self.current.end {
            return Err("expected a distinct later observation");
        }
        let mut events = vec![];
        if self.current.raw.len() >= 1024 && delta.starts_with(char::is_whitespace) {
            let cut = self.current.end;
            let id = self.current.fragment;
            if let Some(record) = self.update(cut, self.current.raw.clone(), Some("size"))? {
                events.push(record);
            }
            *self = Self::new(cut);
            self.current.fragment = id + 1;
        }
        if let Some(record) = self.observe(end, self.current.raw.clone() + delta)? {
            events.push(record);
        }
        Ok(events)
    }
    pub fn drain(&mut self, end: u64, suffix: &str) -> Result<Option<Snapshot>, &'static str> {
        self.update(
            end,
            self.current.raw.clone() + suffix,
            Some(if suffix.is_empty() { "eof" } else { "drain" }),
        )
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn smoke_clock() {
        let mut seen = [0; 2];
        let mut end = [0; 2];
        for (i, p) in Timeline::new([0; 2], [4_800_000; 2]).unwrap().enumerate() {
            assert_eq!(p.track, [0, 1, 1, 0][i % 4]);
            assert_eq!(p.start, end[p.track]);
            assert_eq!(p.end, p.start + 320);
            assert_eq!(p.due, Duration::from_millis((i as u64 / 2 + 1) * 20));
            assert_eq!(p.last, p.end == 4_800_000);
            end[p.track] = p.end;
            seen[p.track] += 1;
        }
        assert_eq!(seen, [15000; 2]);
    }
    #[test]
    fn invalid_ranges() {
        for (offset, len) in [(0, 0), (u64::MAX, 1), (u64::MAX / 62500, 1)] {
            assert!(Timeline::new([offset, 0], [len, 1]).is_err());
        }
    }
}

#[test]
fn rollover_keeps_drain_on_same_watermark() {
    let mut t = Transcript::new(10);
    assert!(t.append(12, "").unwrap().is_empty());
    t.append(50, &"я".repeat(512)).unwrap();
    let e = t.drain(50, "!").unwrap().unwrap();
    assert_eq!(
        (e.fragment, e.revision, e.start, e.stage),
        (1, 2, 10, Stage::Final)
    );
    assert!(e.raw.ends_with('!'));
    let mut t = Transcript::new(10);
    t.append(50, &"я".repeat(512)).unwrap();
    let events = t.append(80, " test").unwrap();
    assert_eq!(events[0].stage, Stage::Final);
    let t = &events[1];
    assert_eq!((t.fragment, t.revision, t.start, t.end), (2, 1, 50, 80));
    assert_eq!(t.raw, " test");
}

#[test]
fn revisions_and_retractions() {
    let mut t = Transcript::new(0);
    for (i, s) in ["Рас", "Расскажи как", "Расскажи когда"].iter().enumerate()
    {
        let v = t.observe(i as u64 + 1, s.to_string()).unwrap().unwrap();
        assert_eq!(v.stable_bytes, if i == 2 { "Расскажи".len() } else { 0 });
        assert_eq!(v.revision, i as u64 + 1);
    }
    assert!(t.observe(3, "Расскажи когда".into()).is_err());
    let v = t.observe(4, "Расскажите как".into()).unwrap().unwrap();
    assert_eq!(
        (v.stage, v.stable_bytes, v.correction_of, v.reason),
        (Stage::Stable, 0, Some(3), "retraction")
    );
    let v = t.observe(5, "Расскажите как было".into()).unwrap().unwrap();
    assert_eq!(v.stable_bytes, "Расскажите".len());
    let v = t.finish(5, "Объясните".into()).unwrap().unwrap();
    assert_eq!(
        (v.stage, v.correction_of, v.reason),
        (Stage::Final, Some(5), "correction")
    );
    assert!(t.finish(6, "".into()).is_err());
    assert!(t.observe(6, "a".into()).is_err());
    assert!(t.append(6, "a").is_err());
}

#[test]
fn shorter_prefix_and_empty_final() {
    let mut t = Transcript::new(1);
    t.observe(2, "как это было".into()).unwrap();
    t.observe(3, "как это было".into()).unwrap();
    let v = t.observe(4, "как там".into()).unwrap().unwrap();
    assert_eq!((v.correction_of, v.stable_bytes), (Some(2), "как".len()));
    let v = t.finish(4, String::new()).unwrap().unwrap();
    assert_eq!(
        (v.stage, v.stable_bytes, v.correction_of),
        (Stage::Final, 0, Some(3))
    );
    let mut silence = Transcript::new(0);
    assert!(silence.drain(100, "").unwrap().is_none());
    assert!(silence.append(101, "a").is_err());
}
