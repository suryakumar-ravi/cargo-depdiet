use crate::{Graph, Result, cargo, duplicates, package_key};
use serde_json::json;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

fn alternative(name: &str) -> Option<&'static str> {
    Some(match name {
        "clap" => "Compare lexopt for simple argument parsing without derive or generated help.",
        "regex" => "Consider regex-lite for simpler expressions without full Unicode support.",
        "reqwest" => "Consider ureq for synchronous HTTP if async support is unnecessary.",
        "tokio" => "For simple blocking tasks compare std::thread and std::net.",
        "chrono" => "For elapsed time or timestamps alone compare std::time.",
        "rand" => "Compare fastrand for non-security-sensitive sampling only.",
        "anyhow" | "thiserror" => "Consider std::error::Error for small, internal error types.",
        "criterion" => {
            "Review plotting and parallelism defaults if the benchmark suite does not need them."
        }
        _ => return None,
    })
}

#[derive(Default)]
struct Tree {
    edges: BTreeMap<String, Graph>,
    direct: Graph,
    defaults: Graph,
}
impl Tree {
    fn parse(text: &str, root: &Path) -> Result<Self> {
        let mut tree = Self::default();
        let mut stack: Vec<String> = vec![];
        for line in text.lines() {
            let Some((depth, row)) = line.split_once('@') else {
                continue;
            };
            let depth: usize = depth.parse().map_err(|_| "unexpected Cargo tree depth")?;
            let row = row.trim_end_matches(" (*)");
            let (id, features) = row.rsplit_once('|').ok_or("unexpected Cargo tree format")?;
            let key = package_key(id, root);
            if depth > stack.len() {
                return Err("inconsistent Cargo tree indentation".into());
            }
            stack.truncate(depth);
            if depth == 1 {
                tree.direct.insert(key.clone());
            }
            if features.split(',').any(|s| s == "default") {
                tree.defaults.insert(key.clone());
            }
            if let Some(parent) = stack.last() {
                tree.edges
                    .entry(parent.clone())
                    .or_default()
                    .insert(key.clone());
            }
            tree.edges.entry(key.clone()).or_default();
            stack.push(key);
        }
        if tree.edges.is_empty() {
            return Err("empty Cargo tree".into());
        }
        Ok(tree)
    }
    fn descendants(&self, key: &str) -> usize {
        let mut seen = BTreeSet::new();
        let mut pending = vec![key];
        while let Some(item) = pending.pop() {
            if seen.insert(item)
                && let Some(children) = self.edges.get(item)
            {
                pending.extend(children.iter().map(String::as_str));
            }
        }
        seen.len() - 1
    }
}

pub fn run(dir: &Path, json: bool) -> Result<()> {
    let text = cargo(
        dir,
        &[
            "tree",
            "--workspace",
            "--locked",
            "--offline",
            "--prefix",
            "depth",
            "--format",
            "@{p}|{f}",
            "-e",
            "normal,build,dev",
        ],
    )?;
    let tree = Tree::parse(&text, &dir.canonicalize()?)?;
    let packages: Graph = tree.edges.keys().cloned().collect();
    let mut ranking = Vec::new();
    for key in &tree.direct {
        let name = key.split_whitespace().next().unwrap_or_default();
        let deps = tree.descendants(key);
        let defaults = tree.defaults.contains(key);
        let hint = alternative(name);
        ranking.push((std::cmp::Reverse(deps), key, defaults, hint));
    }
    ranking.sort();
    let versions = duplicates(&packages);
    if json {
        let rows:Vec<_>=ranking.iter().map(|(count,id,defaults,hint)|json!({"package":id,"reachable":count.0,"default_enabled":defaults,"review":hint})).collect();
        println!(
            "{}",
            json!({"event":"graph","packages":packages,"duplicates":versions,"direct":rows})
        );
        return Ok(());
    }
    println!(
        "{} active packages including workspace members, {} direct dependencies",
        packages.len(),
        ranking.len()
    );
    for (name, v) in versions {
        println!(
            "duplicate {name}: {} (trace with cargo tree -i {name}@VERSION)",
            v.into_iter().collect::<Vec<_>>().join(", ")
        );
    }
    if !ranking.is_empty() {
        println!("Largest direct branches (shared packages can overlap):");
    }
    for (count, key, defaults, hint) in ranking.iter().take(10) {
        println!(
            "  {:>4} reachable  {key}{}",
            count.0,
            if *defaults { "  [review defaults]" } else { "" }
        );
        if let Some(note) = hint {
            println!("        {note}");
        }
    }
    if !ranking.is_empty() {
        println!("Run cargo depdiet --verify to test edits. Branch counts are not savings.");
    }
    Ok(())
}

#[test]
fn shared_edges_expand_once_and_keep_numeric_names() {
    let tree = Tree::parse(
        "0@root v1|\n1@2foo v1|default\n2@x v1|\n3@y v1|\n1@b v1|\n2@x v1| (*)",
        Path::new("."),
    )
    .unwrap();
    assert_eq!(tree.descendants("b v1"), 2);
    assert!(tree.defaults.contains("2foo v1"));
    assert_eq!(tree.edges.len(), 5);
}
