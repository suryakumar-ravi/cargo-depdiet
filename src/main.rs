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
    let out = Command::new("cargo").current_dir(dir).args(args).output()?;
    if !out.status.success() {
        return Err(format!(
            "cargo {} failed\n{}",
            args.join(" "),
            String::from_utf8_lossy(&out.stderr)
        )
        .into());
    }
    Ok(String::from_utf8(out.stdout)?)
}

fn graph(dir: &Path) -> Result<Graph> {
    let tree = cargo(
        dir,
        &[
            "tree",
            "--offline",
            "--prefix",
            "none",
            "--format",
            "{p}",
            "-e",
            "normal,build,dev",
        ],
    )?;
    Ok(tree
        .lines()
        .filter(|s| s.contains(" v"))
        .map(|s| s.trim_end_matches(" (*)").to_owned())
        .collect())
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

fn main() -> Result<()> {
    let mut args = env::args().skip(1).peekable();
    if args.peek().is_some_and(|s| s == "diet") {
        args.next();
    }
    let path = args.next().unwrap_or_else(|| ".".into());
    if path == "--help" {
        println!("cargo diet [directory]   Report offline Cargo tree including dev dependencies");
        return Ok(());
    }
    let dir = Path::new(&path);
    let packages = graph(dir)?;
    println!("{} active packages including root", packages.len());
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
