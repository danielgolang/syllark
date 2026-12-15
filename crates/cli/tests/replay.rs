use std::{
    fs,
    process::Command,
    time::{Duration, Instant},
};

fn wav(n: u32) -> Vec<u8> {
    let mut v = b"RIFF".to_vec();
    v.extend((36 + 2 * n).to_le_bytes());
    v.extend(b"WAVEfmt \x10\0\0\0\x01\0\x01\0\x80\x3e\0\0\0\x7d\0\0\x02\0\x10\0data");
    v.extend((2 * n).to_le_bytes());
    v.resize(44 + n as usize * 2, 0);
    v
}

#[test]
fn cli_contract() {
    let dir = std::env::temp_dir().join(format!("syllark-test-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let run = |right: &[u8], offset: &str| {
        fs::write(dir.join("a.wav"), wav(321)).unwrap();
        fs::write(dir.join("b.wav"), right).unwrap();
        Command::new(env!("CARGO_BIN_EXE_syllark"))
            .current_dir(&dir)
            .args(["replay", "a.wav", "b.wav", "0", offset])
            .output()
            .unwrap()
    };
    let now = Instant::now();
    let result = run(&wav(1), "800");
    assert!(result.status.success());
    assert!(now.elapsed() >= Duration::from_nanos(801 * 62500));
    let text = String::from_utf8(result.stdout).unwrap();
    let rows: Vec<_> = text.lines().collect();
    assert_eq!(rows.len(), 6);
    for (i, line) in rows.iter().enumerate() {
        assert!(line.contains(&format!(r#""seq":{},"#, i + 1)));
        assert!(line.contains(r#""mode":"transport""#));
    }
    assert!(rows[0].contains(r#""track":0,"start_sample":0,"end_sample":320,"due_ns":20000000"#));
    assert!(rows[1].contains(r#""start_sample":320,"end_sample":321,"due_ns":20062500"#));
    assert!(rows[2].contains(r#""kind":"TrackEnded","track":0"#));
    assert!(rows[3].contains(r#""track":1,"start_sample":800,"end_sample":801,"due_ns":50062500"#));
    assert!(rows[4].contains(r#""kind":"TrackEnded","track":1"#));
    assert!(rows[5].contains(r#""kind":"Completed""#));
    let mut bad = vec![wav(0), wav(20)[..45].to_vec(), vec![]];
    for index in [0, 4, 8, 16, 20, 22, 24, 28, 32, 34, 36, 40] {
        let mut v = wav(12);
        v[index] ^= 1;
        bad.push(v);
    }
    for (v, offset) in bad
        .into_iter()
        .map(|v| (v, "0"))
        .chain([(wav(1), "-1"), (wav(1), "18446744073709551615")])
    {
        let result = run(&v, offset);
        assert!(!result.status.success());
        assert!(result.stdout.is_empty());
    }
    fs::remove_dir_all(dir).unwrap();
}
