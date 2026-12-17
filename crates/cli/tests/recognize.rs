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
