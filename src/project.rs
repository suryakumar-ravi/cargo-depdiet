use crate::{Result, cargo};
use serde_json::Value;
use std::{
    fs,
    path::{Path, PathBuf},
};
use tempfile::TempDir;

/// Cargo metadata resolves workspace globs and exclusions without fetching dependencies.
pub fn manifests(root: &Path) -> Result<Vec<PathBuf>> {
    let json: Value = serde_json::from_str(&cargo(
        root,
        &[
            "metadata",
            "--offline",
            "--no-deps",
            "--format-version",
            "1",
        ],
    )?)?;
    let actual = Path::new(
        json["workspace_root"]
            .as_str()
            .ok_or("missing workspace root")?,
    )
    .canonicalize()?;
    if actual != root.canonicalize()? {
        return Err(format!("run from workspace root {}", actual.display()).into());
    }
    let mut paths = Vec::new();
    for package in json["packages"].as_array().ok_or("missing package list")? {
        let manifest = Path::new(
            package["manifest_path"]
                .as_str()
                .ok_or("missing manifest path")?,
        )
        .canonicalize()?;
        paths.push(
            manifest
                .strip_prefix(&actual)
                .map_err(|_| "external workspace members are unsupported")?
                .to_owned(),
        );
        for dep in package["dependencies"]
            .as_array()
            .ok_or("missing dependencies")?
        {
            if let Some(path) = dep["path"].as_str()
                && !Path::new(path).canonicalize()?.starts_with(&actual)
            {
                return Err("dependency outside the workspace, cannot isolate this project".into());
            }
        }
    }
    if paths.is_empty() {
        return Err("no packages found".into());
    }
    paths.sort();
    Ok(paths)
}

pub fn snapshot(source: &Path) -> Result<TempDir> {
    let temp = tempfile::tempdir()?;
    if temp
        .path()
        .canonicalize()?
        .starts_with(source.canonicalize()?)
    {
        return Err("temporary directory inside input".into());
    }
    copy_tree(source, temp.path())?;
    Ok(temp)
}

fn copy_tree(from: &Path, to: &Path) -> Result<()> {
    for entry in fs::read_dir(from)? {
        let e = entry?;
        let name = e.file_name();
        if name == "target" || name == ".git" {
            continue;
        }
        let out = to.join(name);
        let kind = e.file_type()?;
        if kind.is_dir() {
            fs::create_dir(&out)?;
            copy_tree(&e.path(), &out)?;
        } else if kind.is_file() {
            fs::copy(e.path(), out)?;
        } else {
            return Err(
                format!("unsupported file or symbolic link: {}", e.path().display()).into(),
            );
        }
    }
    Ok(())
}
