mod project;
mod trial;
use std::{
    collections::{BTreeMap, BTreeSet},
    env,
    error::Error,
    path::Path,
    process::Command,
};

type Result<T> = std::result::Result<T, Box<dyn Error>>;
type Graph = BTreeSet<String>;

fn cargo(dir: &Path, args: &[&str]) -> Result<String> {
    let out = Command::new("cargo")
        .env("CARGO_TARGET_DIR", dir.canonicalize()?.join("target"))
        .env("CARGO_TERM_COLOR", "never")
        .env_remove("CARGO_REGISTRY_TOKEN")
        .current_dir(dir)
        .args(args)
        .output()?;
    if !out.status.success() {
        return Err(format!(
            "cargo {} failed\n{}\n{}",
            args.join(" "),
            String::from_utf8_lossy(&out.stderr),
            String::from_utf8_lossy(&out.stdout)
        )
        .into());
    }
    Ok(String::from_utf8(out.stdout)?)
}

fn graph(dir: &Path, locked: bool) -> Result<Graph> {
    let mut args = vec![
        "tree",
        "--workspace",
        "--offline",
        "--prefix",
        "none",
        "--format",
        "{p}",
        "-e",
        "normal,build,dev",
    ];
    if locked {
        args.push("--locked");
    }
    let tree = cargo(dir, &args)?;
    let root = dir.canonicalize()?;
    let prefix = format!("({}", root.display());
    let packages: Graph = tree
        .lines()
        .filter(|s| s.contains(" v"))
        .map(|s| s.trim_end_matches(" (*)").replace(&prefix, "(."))
        .collect();
    if packages.is_empty() {
        return Err("Cargo returned an empty package graph".into());
    }
    Ok(packages)
}

fn duplicates(packages: &Graph) -> BTreeMap<&str, BTreeSet<&str>> {
    let mut versions = BTreeMap::new();
    for line in packages {
        let mut parts = line.split_whitespace();
        if let (Some(name), Some(version)) = (parts.next(), parts.next()) {
            versions
                .entry(name)
                .or_insert_with(BTreeSet::new)
                .insert(version);
        }
    }
    versions.retain(|_, v| v.len() > 1);
    versions
}

fn main() {
    if let Err(e) = run() {
        eprintln!("cargo-depdiet: {e}");
        std::process::exit(1)
    }
}

fn run() -> Result<()> {
    let mut args = env::args().skip(1).peekable();
    if args.peek().is_some_and(|s| s == "depdiet") {
        args.next();
    }
    let bench = args.peek().is_some_and(|s| s == "--bench");
    let verify = bench || args.peek().is_some_and(|s| s == "--verify");
    if verify {
        args.next();
    }
    let path = args.next().unwrap_or_else(|| ".".into());
    if path == "--help" || path == "-h" {
        println!(
            "cargo depdiet [--verify|--bench] [directory]

Default    Count packages and duplicate versions in the locked host graph.
--verify   Check targets and run tests for edits that shrink the graph.
--bench    Also time four pairs of clean test builds per passing edit.

Run cargo fetch in the target project first. Use only trusted projects.
Trials execute project code in a temporary copy. Review feature changes manually."
        );
        return Ok(());
    }
    if path.starts_with('-') {
        return Err(format!("unknown option {path}, see --help").into());
    }
    let dir = Path::new(&path);
    if !dir.join("Cargo.toml").is_file() {
        return Err(format!("no Cargo.toml in {path}").into());
    }
    if args.next().is_some() {
        return Err("unexpected argument".into());
    }
    if verify {
        return trial::run(dir, bench);
    }
    let packages = graph(dir, true)?;
    println!(
        "{} active packages including workspace members",
        packages.len()
    );
    for (name, versions) in duplicates(&packages) {
        println!(
            "duplicate {name}: {}",
            versions.into_iter().collect::<Vec<_>>().join(", ")
        );
    }
    Ok(())
}

#[test]
fn groups_versions_by_name() {
    let g = ["a v1.0.0", "a v2.0.0", "b v1.0.0"]
        .map(String::from)
        .into();
    let d = duplicates(&g);
    assert_eq!(d.len(), 1);
    assert_eq!(d["a"].len(), 2);
}
