#![cfg(feature = "native-tests")]
use std::{env, fs, process::Command};
#[test]
fn offline_smoke_and_corruption() {
    let model = env::var("SYLLARK_MODEL").unwrap();
    let dll = env::var("SYLLARK_DLL").unwrap();
    let wav = env::var("SYLLARK_SHORT").unwrap();
    let run = |dir: &str, lib: &str| {
        Command::new(env!("CARGO_BIN_EXE_syllark"))
            .args(["recognize", dir, lib, &wav])
            .output()
            .unwrap()
    };
    let out = run(&model, &dll);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(
        String::from_utf8(out.stdout).unwrap().trim(),
        "Расскажите, чем вы занимались на последнем проекте?"
    );
    let dir = env::temp_dir().join(format!("syllark-bad-model-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let bad = dir.to_str().unwrap();
    let missing = run(bad, &dll);
    assert!(!missing.status.success() && missing.stdout.is_empty());
    assert!(String::from_utf8_lossy(&missing.stderr).contains("pieces.txt"));
    fs::write(dir.join("pieces.txt"), [0; 5961]).unwrap();
    for result in [run(bad, &dll), run(&model, &wav)] {
        assert!(!result.status.success() && result.stdout.is_empty());
        assert!(String::from_utf8_lossy(&result.stderr).contains("SHA-256"));
    }
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn independent_eof_and_live_partials() {
    let model = env::var("SYLLARK_MODEL").unwrap();
    let dll = env::var("SYLLARK_DLL").unwrap();
    let wav = env::var("SYLLARK_SHORT").unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_syllark"))
        .args(["stream", &model, &dll, &wav, &wav, "0", "48000"])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let mut ended = [false; 2];
    let mut last = [String::new(), String::new()];
    let mut rev = [0; 2];
    let mut completed = false;
    let mut after_first = false;
    let mut stable = [0; 2];
    let mut finals = [false; 2];
    let mut boundaries = [false; 2];
    for (i, line) in std::str::from_utf8(&out.stdout)
        .unwrap()
        .lines()
        .enumerate()
    {
        let v: serde_json::Value = serde_json::from_str(line).unwrap();
        assert!(!completed);
        assert_eq!(v["seq"], i + 1);
        if i == 0 {
            assert_eq!(v["kind"], "Started");
            continue;
        }
        if v["kind"] == "Completed" {
            completed = true;
            continue;
        }
        let t = v["track"].as_u64().unwrap() as usize;
        assert!(!ended[t]);
        match v["kind"].as_str().unwrap() {
            "Partial" | "Stable" | "Final" => {
                assert!(!finals[t]);
                assert_eq!(v["raw"], v["rendered"]);
                assert!(v["correction_of"].is_null());
                after_first |= ended[0] && t == 1;
                rev[t] += 1;
                assert_eq!(v["fragment"], 1);
                assert_eq!(v["revision"], rev[t]);
                assert_eq!(v["start_sample"], t * 48000);
                let raw = v["raw"].as_str().unwrap();
                assert!(raw.starts_with(&last[t]));
                let n = v["stable_bytes"].as_u64().unwrap() as usize;
                assert!(raw.is_char_boundary(n) && n >= stable[t]);
                if v["kind"] == "Final" {
                    assert!(stable[t] > 0);
                    assert_eq!(n, raw.len());
                    finals[t] = true;
                } else {
                    assert!(raw.len() > last[t].len());
                    assert_eq!(v["kind"] == "Stable", n > 0);
                    if n > 0 {
                        assert!(raw[n..].starts_with(char::is_whitespace));
                        assert!(last[t][n..].starts_with(char::is_whitespace));
                    }
                }
                stable[t] = n;
                last[t] = raw.to_owned();
            }
            "Boundary" => {
                assert!(finals[t] && !boundaries[t]);
                assert_eq!(v["fragment"], 1);
                boundaries[t] = true;
            }
            "TrackEnded" => {
                assert!(boundaries[t]);
                ended[t] = true;
            }
            "Packet" => {}
            _ => panic!("unexpected event"),
        }
    }
    assert!(completed && after_first && ended == [true; 2]);
    for text in last {
        assert_eq!(text, "Расскажите, чем вы занимались на последнем проекте?");
    }
}

#[test]
fn silent_partner_cannot_inherit_speech() {
    let model = env::var("SYLLARK_MODEL").unwrap();
    let dll = env::var("SYLLARK_DLL").unwrap();
    let speech = env::var("SYLLARK_SHORT").unwrap();
    // ffmpeg may insert metadata chunks before the PCM payload.
    let mut pcm = fs::read(&speech).unwrap();
    let mut pos = 12;
    loop {
        let size = u32::from_le_bytes(pcm[pos + 4..pos + 8].try_into().unwrap()) as usize;
        if &pcm[pos..pos + 4] == b"data" {
            pcm[pos + 8..pos + 8 + size].fill(0);
            break;
        }
        pos += 8 + size + size % 2;
    }
    let path = env::temp_dir().join(format!("syllark-silence-{}.wav", std::process::id()));
    let silence = path.to_str().unwrap();
    let mut file = fs::File::create_new(&path).unwrap();
    std::io::Write::write_all(&mut file, &pcm).unwrap();
    drop(file);
    let mut reference = None;
    for (speaker, tracks) in [
        (0, [speech.as_str(), silence]),
        (1, [silence, speech.as_str()]),
    ] {
        let out = Command::new(env!("CARGO_BIN_EXE_syllark"))
            .args(["stream", &model, &dll])
            .args(tracks)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        let mut observed = vec![];
        for line in std::str::from_utf8(&out.stdout).unwrap().lines() {
            let e: serde_json::Value = serde_json::from_str(line).unwrap();
            if e.get("raw").is_some() {
                assert_eq!(e["track"], speaker);
                observed.push((e["end_sample"].clone(), e["raw"].clone(), e["kind"].clone()));
            }
        }
        let last = observed.last().unwrap();
        assert_eq!(last.2, "Final");
        assert_eq!(
            last.1,
            "Расскажите, чем вы занимались на последнем проекте?"
        );
        if let Some(first) = reference.replace(observed.clone()) {
            assert_eq!(first, observed);
        }
    }
    fs::remove_file(path).unwrap();
}
