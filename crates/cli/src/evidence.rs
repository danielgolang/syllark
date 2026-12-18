//! Independent of the transcript's agreement heuristic. Only for v1 greedy decoding.
use super::Result;
use syllark_core::{Snapshot, Stage};

pub(super) struct Evidence {
    decoded: String,
    fragment: u64,
    revision: u64,
    start: u64,
    end: u64,
    promised: usize,
    sealed: bool,
}

impl Evidence {
    pub(super) fn new(offset: u64) -> Self {
        Self {
            decoded: String::new(),
            fragment: 1,
            revision: 0,
            start: offset,
            end: offset,
            promised: 0,
            sealed: false,
        }
    }

    // Consume the exact decoder delta once. Size rotation seals the OLD
    // fragment before any byte of the new delta is attributed to it.
    pub(super) fn check(
        &mut self,
        end: u64,
        delta: &str,
        events: &[Snapshot],
        drain: bool,
    ) -> Result<()> {
        if self.sealed || end < self.end {
            return Err("closed or reversed decoder stream".into());
        }
        self.sealed = drain;
        let rotate = !drain && self.decoded.len() >= 1024 && delta.starts_with(char::is_whitespace);
        let visible = !delta.is_empty() || (drain && !self.decoded.is_empty());
        if events.len() != usize::from(rotate) + usize::from(visible) {
            return Err("unexpected snapshot count".into());
        }
        if rotate {
            let v = &events[0];
            if v.reason != "size" {
                return Err("expected rotation".into());
            }
            self.verify(v, self.end, true)?;
            *self = Self {
                fragment: self.fragment + 1,
                ..Self::new(self.end)
            };
        }
        if !drain && visible && events[usize::from(rotate)].stable_bytes > 0 {
            let n = events[usize::from(rotate)].stable_bytes;
            if !self
                .decoded
                .get(n..)
                .is_some_and(|tail| tail.starts_with(char::is_whitespace))
                || self.decoded[..n].ends_with(char::is_whitespace)
            {
                return Err("missing prior boundary".into());
            }
        }
        self.decoded.push_str(delta);
        if visible {
            self.verify(&events[usize::from(rotate)], end, drain)?;
        }
        Ok(())
    }

    fn verify(&mut self, v: &Snapshot, end: u64, seal: bool) -> Result<()> {
        let n = v.stable_bytes;
        if v.fragment != self.fragment
            || v.revision != self.revision + 1
            || v.start != self.start
            || v.end != end
            || end < self.end
            || (!seal && end == self.end)
            || v.raw != self.decoded
            || !v.raw.is_char_boundary(n)
            || n < self.promised
            || v.correction_of.is_some()
            || (seal && (v.stage != Stage::Final || n != v.raw.len()))
            || (!seal
                && (v.stage
                    != if n == 0 {
                        Stage::Partial
                    } else {
                        Stage::Stable
                    }
                    || (n > 0 && !v.raw[n..].starts_with(char::is_whitespace))))
        {
            return Err("unsubstantiated greedy transcript".into());
        }
        self.end = end;
        self.revision = v.revision;
        self.promised = n;
        Ok(())
    }
}

#[test]
fn rejects_unobserved_words_and_missing_events() {
    use syllark_core::Transcript;
    let events = Transcript::new(0).append(1, "текст").unwrap();
    assert!(Evidence::new(0).check(1, "звук", &events, false).is_err());
    assert!(Evidence::new(0).check(1, "", &events, false).is_err());
    assert!(Evidence::new(0).check(1, "текст", &[], false).is_err());
    for i in 0..6 {
        let mut bad = events.clone();
        let v = &mut bad[0];
        match i {
            0 => v.start = 1,
            1 => v.end = 0,
            2 => v.revision += 1,
            3 => v.fragment += 1,
            4 => v.stable_bytes = 1,
            _ => v.stage = Stage::Final,
        }
        assert!(Evidence::new(0).check(1, "текст", &bad, false).is_err());
    }
}

#[test]
fn rotate_then_drain() {
    let mut t = syllark_core::Transcript::new(0);
    let mut e = Evidence::new(0);
    for (end, delta) in [(1, "я".repeat(512)), (2, " два".into())] {
        e.check(end, &delta, &t.append(end, &delta).unwrap(), false)
            .unwrap();
    }
    let final_event = t.drain(2, "!").unwrap();
    e.check(2, "!", final_event.as_slice(), true).unwrap();
    assert!(e.check(2, "", &[], true).is_err());
}
