use std::{fs, path::Path, process::Command};

fn package(path: &Path, name: &str, extra: &str, source: &str) {
    fs::create_dir_all(path.join("src")).unwrap();
    fs::write(
        path.join("Cargo.toml"),
        format!("[package]\nname='{name}'\nversion='1.0.0'\nedition='2024'\n{extra}"),
    )
    .unwrap();
    fs::write(path.join("src/lib.rs"), source).unwrap();
}

#[test]
fn verifies_edits_without_writing_to_input() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    package(&dir.join("needed"), "needed", "", "pub fn run(){}");
    package(&dir.join("extra"), "extra", "", "");
    package(
        dir,
        "demo",
        "[dependencies]\nneeded={path='needed'}\nextra={path='extra'}",
        "pub fn call(){needed::run()}",
    );
    let before = fs::read(dir.join("Cargo.toml")).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_cargo-depdiet"))
        .args(["depdiet", "--verify"])
        .arg(dir)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let report = String::from_utf8(out.stdout).unwrap();
    assert!(
        report.contains("reject remove dependencies.needed"),
        "{report}"
    );
    assert!(
        report.contains("PASS remove dependencies.extra: 3 -> 2"),
        "{report}"
    );
    assert_eq!(fs::read(dir.join("Cargo.toml")).unwrap(), before);
    assert!(!dir.join("Cargo.lock").exists());
    assert!(!dir.join("target").exists());
}
