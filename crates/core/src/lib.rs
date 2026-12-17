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

/// Snapshot state for one track. Rotate only between observations.
/// The decoder remains continuous across these storage boundaries.
pub struct Transcript {
    pub fragment: u64,
    pub revision: u64,
    pub start: u64,
    pub end: u64,
    pub raw: String,
}
impl Transcript {
    pub fn new(offset: u64) -> Self {
        Self {
            fragment: 1,
            revision: 0,
            start: offset,
            end: offset,
            raw: String::new(),
        }
    }
    pub fn append(&mut self, end: u64, delta: &str) -> bool {
        if delta.is_empty() {
            return false;
        }
        if self.raw.len() >= 1024 && end > self.end {
            self.fragment += 1;
            self.revision = 0;
            self.start = self.end;
            self.raw.clear();
        }
        self.raw.push_str(delta);
        self.end = end;
        self.revision += 1;
        true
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
    assert!(!t.append(12, ""));
    t.append(50, &"я".repeat(512));
    t.append(50, "!");
    assert_eq!((t.fragment, t.revision, t.start), (1, 2, 10));
    t.append(80, " test");
    assert_eq!((t.fragment, t.revision, t.start, t.end), (2, 1, 50, 80));
    assert_eq!(t.raw, " test");
}
