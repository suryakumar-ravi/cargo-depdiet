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
        report.contains("reject Cargo.toml: remove dependencies.needed"),
        "{report}"
    );
    assert!(
        report.contains("PASS Cargo.toml: remove dependencies.extra: 3 -> 2"),
        "{report}"
    );
    assert_eq!(fs::read(dir.join("Cargo.toml")).unwrap(), before);
    assert!(!dir.join("Cargo.lock").exists());
    assert!(!dir.join("target").exists());
}

fn invoke(root: &Path, args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_cargo-depdiet"))
        .args(args)
        .arg(root)
        .output()
        .unwrap()
}

#[test]
fn workspace_trials_start_pristine_and_cover_nondefault_members() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    fs::write(
        root.join("Cargo.toml"),
        "[workspace]\nmembers=['a','b']\nexclude=['unused']\nresolver='2'\ndefault-members=['a']\n",
    )
    .unwrap();
    package(&root.join("a"), "first", "", "");
    package(&root.join("unused"), "unused", "", "");
    package(
        &root.join("b"),
        "second",
        "[dependencies]\nunused={path='../unused'}",
        r#"#[test] fn fresh(){let p=std::path::Path::new("marker");assert!(!p.exists());std::fs::write(p,"ok").unwrap();}"#,
    );
    let out = invoke(root, &["--verify"]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let report = String::from_utf8(out.stdout).unwrap().replace('\\', "/");
    assert!(
        report.contains("PASS b/Cargo.toml: remove dependencies.unused: 3 -> 2"),
        "{report}"
    );
    assert!(!root.join("b/marker").exists());
    assert!(!root.join("Cargo.lock").exists());
    let child = invoke(&root.join("b"), &["--verify"]);
    assert!(!child.status.success());
    assert!(String::from_utf8_lossy(&child.stderr).contains("workspace root"));
}

#[test]
fn failing_baseline_stops_trials() {
    let tmp = tempfile::tempdir().unwrap();
    package(
        tmp.path(),
        "bad",
        "",
        "compile_error!(\"baseline sentinel\");",
    );
    let out = invoke(tmp.path(), &["--verify"]);
    assert!(!out.status.success());
    let msg = String::from_utf8_lossy(&out.stderr);
    assert!(
        msg.contains("baseline failed") && msg.contains("baseline sentinel"),
        "{msg}"
    );
    assert!(out.stdout.is_empty());
}

#[cfg(unix)]
#[test]
fn refuses_symlinks() {
    let tmp = tempfile::tempdir().unwrap();
    package(tmp.path(), "demo", "", "");
    std::os::unix::fs::symlink("src", tmp.path().join("alias")).unwrap();
    let out = invoke(tmp.path(), &["--verify"]);
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("symbolic link"));
}

#[test]
fn reports_version_and_rejects_conflicting_modes() {
    let tmp = tempfile::tempdir().unwrap();
    let version = invoke(tmp.path(), &["depdiet", "--version"]);
    assert_eq!(
        String::from_utf8_lossy(&version.stdout).trim(),
        concat!("cargo-depdiet ", env!("CARGO_PKG_VERSION"))
    );
    for flags in [
        vec!["--bench", "--verify"],
        vec!["--unknown"],
        vec!["--verify", "--verify"],
    ] {
        assert!(!invoke(tmp.path(), &flags).status.success());
    }
}

#[test]
fn emits_parseable_json_lines() {
    let t = tempfile::tempdir().unwrap();
    package(t.path(), "demo", "", "");
    let out = invoke(t.path(), &["depdiet", "--json", "--verify"]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let lines: Vec<serde_json::Value> = String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(|s| serde_json::from_str(s).unwrap())
        .collect();
    assert_eq!(lines[0]["event"], "baseline");
    assert_eq!(lines[1]["tried"], 0);
    assert_eq!(lines[1]["event"], "summary");
}

#[test]
fn bench_only_times_verified_reductions_and_preserves_lock() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    package(&root.join("leaf"), "leaf", "", "");
    package(
        &root.join("middle"),
        "middle",
        "[features]\ndefault=['dep:leaf']\n[dependencies]\nleaf={path='../leaf', optional=true}",
        "pub fn run(){}",
    );
    package(
        root,
        "demo",
        "[dependencies]\nmiddle={path='middle'}",
        "pub fn call(){middle::run()}",
    );
    let lock = Command::new("cargo")
        .args(["generate-lockfile", "--offline"])
        .current_dir(root)
        .output()
        .unwrap();
    assert!(lock.status.success());
    let original = fs::read(root.join("Cargo.lock")).unwrap();
    let output = invoke(root, &["--json", "--bench"]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let records: Vec<serde_json::Value> = String::from_utf8_lossy(&output.stdout)
        .lines()
        .map(|s| serde_json::from_str(s).unwrap())
        .collect();
    assert_eq!(records[1]["status"], "rejected");
    assert_eq!(records[2]["status"], "passed");
    assert_eq!(records[2]["detail"]["remaining"], 2);
    assert_eq!(records[3]["event"], "benchmark");
    for field in ["before_seconds", "after_seconds"] {
        assert_eq!(records[3][field].as_array().unwrap().len(), 4);
    }
    assert_eq!(records[4]["passed"], 1);
    assert_eq!(fs::read(root.join("Cargo.lock")).unwrap(), original);
}

#[test]
fn external_dependencies_are_rejected() {
    let tmp = tempfile::tempdir().unwrap();
    package(&tmp.path().join("outside"), "outside", "", "");
    let dir = tmp.path().join("inside");
    package(
        &dir,
        "inside",
        "[dependencies]\noutside={ path='../outside' }",
        "",
    );
    let out = invoke(&dir, &["--verify"]);
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("outside the workspace"));
}

#[test]
fn release_profile_reports_binaries_and_timings() {
    let tmp = tempfile::tempdir().unwrap();
    package(tmp.path(), "cli_fixture", "", "");
    fs::write(tmp.path().join("src/main.rs"), "fn main(){}").unwrap();
    assert!(
        Command::new("cargo")
            .args(["generate-lockfile", "--offline"])
            .current_dir(tmp.path())
            .status()
            .unwrap()
            .success()
    );
    let out = invoke(tmp.path(), &["--json", "--profile"]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let report: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(report["event"], "profile");
    assert!(report["binaries"][0]["bytes"].as_u64().unwrap() > 0);
    assert!(!report["units"].as_array().unwrap().is_empty());
    assert!(!tmp.path().join("target").exists());
}

#[test]
fn selected_fix_requires_clean_git_and_can_be_rolled_back() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    package(&root.join("extra"), "extra", "", "");
    package(root, "demo", "[dependencies]\nextra={path='extra'}", "");
    let git = |args: &[&str]| {
        let out = Command::new("git")
            .current_dir(root)
            .args(args)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        out.stdout
    };
    git(&["init", "-q"]);
    git(&["config", "core.autocrlf", "false"]);
    assert!(
        Command::new("cargo")
            .args(["generate-lockfile", "--offline"])
            .current_dir(root)
            .status()
            .unwrap()
            .success()
    );
    git(&["add", "."]);
    git(&[
        "-c",
        "user.name=Fixture",
        "-c",
        "user.email=fixture@example.invalid",
        "-c",
        "commit.gpgsign=false",
        "commit",
        "-qm",
        "Fixture",
    ]);
    let before = fs::read(root.join("Cargo.lock")).unwrap();
    let flag = "--fix=Cargo.toml:remove:dependencies.extra";
    fs::write(root.join("untracked"), "keep me").unwrap();
    assert!(!invoke(root, &[flag]).status.success());
    fs::remove_file(root.join("untracked")).unwrap();
    let result = invoke(root, &[flag]);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert!(
        !fs::read_to_string(root.join("Cargo.toml"))
            .unwrap()
            .contains("extra=")
    );
    assert_ne!(fs::read(root.join("Cargo.lock")).unwrap(), before);
    let back = invoke(root, &["--rollback"]);
    assert!(
        back.status.success(),
        "{}",
        String::from_utf8_lossy(&back.stderr)
    );
    assert_eq!(fs::read(root.join("Cargo.lock")).unwrap(), before);
    assert!(git(&["status", "--porcelain"]).is_empty());
    assert!(!invoke(root, &["--rollback"]).status.success());
    assert!(!invoke(root, &["--fix=bad"]).status.success());
}
