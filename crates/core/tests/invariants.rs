use syllark_core::{Stage, Transcript};

#[test]
fn exhaustive_replacements() {
    // Enumerate all three-observation traces over this finite corpus.
    let texts = [
        "",
        "a",
        "ab",
        "a b",
        "a b c",
        "a b cd",
        "a bc",
        "a  bc",
        "a\tb",
        "a\u{2003}b",
        "я",
        "я тут",
        "я там",
        "🙂 b",
        "🙂 c",
    ];
    for a in texts {
        for b in texts {
            for c in texts {
                for seal in [false, true] {
                    let mut t = Transcript::new(0);
                    let mut promise = String::new();
                    let mut rev = 0;
                    for (n, s) in [a, b, c].into_iter().enumerate() {
                        let end = n as u64 + 1;
                        let final_now = n == 2 && seal;
                        let event = if final_now {
                            t.finish(end, s.into())
                        } else {
                            t.observe(end, s.into())
                        }
                        .unwrap();
                        let Some(v) = event else {
                            assert!(s.is_empty() && rev == 0);
                            continue;
                        };
                        let stable = &v.raw[..v.stable_bytes];
                        let intact = promise.is_empty()
                            || (stable.starts_with(&promise)
                                && (s == promise
                                    || s[promise.len()..].starts_with(char::is_whitespace)));
                        assert_eq!(
                            v.correction_of,
                            (!intact).then_some(rev),
                            "{a:?} {b:?} {c:?}"
                        );
                        if !intact {
                            assert_eq!(
                                v.reason,
                                if stable.is_empty() {
                                    "retraction"
                                } else {
                                    "correction"
                                }
                            );
                        }
                        rev += 1;
                        assert_eq!((v.revision, v.end, v.raw.as_str()), (rev, end, s));
                        assert_eq!(v.stage == Stage::Final, final_now);
                        if final_now {
                            assert_eq!(stable, s);
                        }
                        promise = stable.into();
                    }
                    if seal {
                        assert!(t.observe(4, "x".into()).is_err());
                        assert!(t.append(4, "x").is_err());
                        assert!(t.finish(4, "x".into()).is_err());
                        assert!(t.drain(4, "x").is_err());
                    } else {
                        assert!(t.observe(3, "late".into()).is_err());
                        assert!(t.finish(2, "late".into()).is_err());
                        assert!(t.drain(3, "").is_ok());
                    }
                }
            }
        }
    }
}
