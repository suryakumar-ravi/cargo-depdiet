//! Only apply a verified patch to an unchanged, tracked Git checkout.
use crate::Result;
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    process::Command,
};

fn git(root: &Path, args: &[&str]) -> Result<String> {
    let out = Command::new("git").current_dir(root).args(args).output()?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).into_owned().into());
    }
    Ok(String::from_utf8(out.stdout)?.trim().into())
}

fn journal(root: &Path) -> Result<PathBuf> {
    let top = git(root, &["rev-parse", "--show-toplevel"])?;
    if Path::new(&top).canonicalize()? != root.canonicalize()? {
        return Err("fix requires the Git repository root".into());
    }
    let head = git(root, &["rev-parse", "--verify", "HEAD"])?;
    let dir = git(root, &["rev-parse", "--absolute-git-dir"])?;
    Ok(Path::new(&dir).join(format!("depdiet-{head}.patch")))
}

pub fn check(root: &Path) -> Result<()> {
    if !git(root, &["status", "--porcelain", "--untracked-files=normal"])?.is_empty() {
        return Err("fix requires a clean Git checkout".into());
    }
    if journal(root)?.exists() {
        return Err("existing DepDiet rollback patch for this commit".into());
    }
    git(root, &["ls-files", "--error-unmatch", "--", "Cargo.lock"])?;
    Ok(())
}

fn apply(root: &Path, patch: &Path, reverse: bool) -> Result<()> {
    let mut args = vec!["apply", "--whitespace=nowarn", "-p1"];
    if reverse {
        args.push("--reverse");
    }
    let file = patch.to_str().ok_or("invalid patch path")?;
    args.extend(["--check", file]);
    git(root, &args)?;
    args.remove(args.len() - 2);
    git(root, &args)?;
    Ok(())
}

pub fn rollback(root: &Path) -> Result<()> {
    let patch = journal(root)?;
    if !patch.is_file() {
        return Err("no DepDiet patch for current HEAD".into());
    }
    if !git(root, &["diff", "--cached", "--name-only"])?.is_empty() {
        return Err("unstage changes before rollback".into());
    }
    apply(root, &patch, true)?;
    fs::remove_file(patch)?;
    Ok(())
}

pub fn install(root: &Path, base: &Path, manifest: &Path, toml: &str, lock: &[u8]) -> Result<()> {
    let temp = tempfile::tempdir()?;
    for (path, data) in [(manifest, toml.as_bytes()), (Path::new("Cargo.lock"), lock)] {
        git(
            root,
            &[
                "--literal-pathspecs",
                "ls-files",
                "--error-unmatch",
                "--",
                path.to_str().ok_or("invalid manifest path")?,
            ],
        )?;
        let original = fs::read(base.join(path))?;
        if fs::read(root.join(path))? != original {
            return Err("input changed during verification".into());
        }
        for (variant, bytes) in [("before", original.as_slice()), ("after", data)] {
            let dst = temp.path().join(variant).join(path);
            fs::create_dir_all(dst.parent().unwrap())?;
            fs::write(dst, bytes)?;
        }
    }
    let diff = Command::new("git")
        .current_dir(temp.path())
        .args([
            "diff",
            "--no-index",
            "--no-prefix",
            "--no-ext-diff",
            "--no-textconv",
            "--no-color",
            "--binary",
            "before",
            "after",
        ])
        .output()?;
    if diff.status.code() != Some(1) || diff.stdout.is_empty() {
        return Err("failed to prepare patch".into());
    }
    check(root)?;
    let patch = journal(root)?;
    let mut file = fs::File::create_new(&patch)?;
    file.write_all(&diff.stdout)?;
    file.sync_all()?;
    drop(file);
    if let Err(e) = apply(root, &patch, false) {
        fs::remove_file(&patch)?;
        return Err(e);
    }
    Ok(())
}
