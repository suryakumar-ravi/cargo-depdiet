mod project;
mod trial;
use serde_json::json;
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
    let native = prefix.replace(r"(\\?\", "(");
    let packages: Graph = tree
        .lines()
        .filter(|s| s.contains(" v"))
        .map(|s| {
            s.trim_end_matches(" (*)")
                .replace(&prefix, "(.")
                .replace(&native, "(.")
        })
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
    let mut mode = None;
    let mut path = None;
    let mut json = false;
    let mut literal = false;
    for arg in args {
        match arg.as_str() {
            _ if literal => {}
            "--" => {
                literal = true;
                continue;
            }
            "-V" | "--version" => {
                println!("cargo-depdiet {}", env!("CARGO_PKG_VERSION"));
                return Ok(());
            }
            "--json" => {
                json = true;
                continue;
            }
            "--verify" | "--bench" => {
                if mode.replace(arg).is_some() {
                    return Err("choose one of --verify or --bench".into());
                }
                continue;
            }
            "-h" | "--help" => {
                println!(
                    "cargo depdiet [--verify | --bench] [--json] [--] [directory]

Default    Count packages and duplicate versions in the locked workspace graph.
--verify   Check targets and run tests for edits that shrink the graph.
--bench    Also time four pairs of clean test builds per passing edit.
--json     Emit one JSON object per line.
-V         Print version.

Run cargo fetch in the project first. Use only trusted projects.
Trials execute project code in temporary copies. Review feature changes manually."
                );
                return Ok(());
            }
            s if s.starts_with('-') => {
                return Err(format!("unknown option {arg}, see --help").into());
            }
            _ => {}
        }
        if path.replace(arg).is_some() {
            return Err("expected one project directory".into());
        }
    }
    let path = path.unwrap_or_else(|| ".".into());
    let dir = Path::new(&path);
    if !dir.join("Cargo.toml").is_file() {
        return Err(format!("no Cargo.toml in {path}").into());
    }
    if let Some(mode) = mode {
        return trial::run(dir, mode == "--bench", json);
    }
    let packages = graph(dir, true)?;
    if json {
        println!(
            "{}",
            json!({"event":"graph","packages":packages,"duplicates":duplicates(&packages)})
        );
        return Ok(());
    }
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
