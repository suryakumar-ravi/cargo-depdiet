use crate::{Result, cargo, graph};
use std::{fs, path::Path};
use toml_edit::{DocumentMut, InlineTable, Item, value};

fn copy_tree(from: &Path, to: &Path) -> Result<()> {
    for entry in fs::read_dir(from)? {
        let e = entry?;
        let name = e.file_name();
        if name == "target" || name == ".git" {
            continue;
        }
        let out = to.join(name);
        if e.file_type()?.is_dir() {
            fs::create_dir(&out)?;
            copy_tree(&e.path(), &out)?;
        } else if e.file_type()?.is_file() {
            fs::copy(e.path(), out)?;
        } else {
            return Err(format!("unsupported file: {}", e.path().display()).into());
        }
    }
    Ok(())
}

fn disable_defaults(item: &mut Item) {
    if let Some(version) = item.as_str() {
        let mut table = InlineTable::new();
        table.insert("version", version.into());
        *item = value(table);
    }
    item["default-features"] = value(false);
}

fn candidates(doc: &DocumentMut) -> Vec<(String, String)> {
    let mut edits = vec![];
    for section in ["dependencies", "dev-dependencies", "build-dependencies"] {
        let Some(table) = doc.get(section).and_then(Item::as_table_like) else {
            continue;
        };
        for (name, item) in table.iter() {
            if ["optional", "workspace"]
                .iter()
                .any(|key| item.get(key).and_then(Item::as_bool) == Some(true))
            {
                continue;
            }
            let mut removed = doc.clone();
            removed[section].as_table_like_mut().unwrap().remove(name);
            edits.push((format!("remove {section}.{name}"), removed.to_string()));
            if item.get("default-features").and_then(Item::as_bool) != Some(false)
                && item.get("default_features").is_none()
            {
                let mut lean = doc.clone();
                disable_defaults(&mut lean[section][name]);
                edits.push((
                    format!("disable defaults {section}.{name}"),
                    lean.to_string(),
                ));
            }
        }
    }
    edits
}

fn validate(dir: &Path) -> Result<()> {
    cargo(
        dir,
        &["check", "--offline", "--all-targets", "--all-features"],
    )?;
    cargo(dir, &["test", "--offline"])?;
    Ok(())
}

pub fn run(source: &Path, bench: bool) -> Result<()> {
    let temp = tempfile::tempdir()?;
    let dir = temp.path();
    if dir.starts_with(source.canonicalize()?) {
        return Err("temporary directory inside input".into());
    }
    copy_tree(source, dir)?;
    let manifest = dir.join("Cargo.toml");
    let doc = fs::read_to_string(&manifest)?.parse::<DocumentMut>()?;
    if doc.contains_key("workspace") || !doc.contains_key("package") {
        return Err("verification requires a standalone package".into());
    }
    let base = graph(dir, false)?;
    validate(dir).map_err(|e| format!("baseline failed: {e}"))?;
    println!("baseline passed ({} packages)", base.len());
    let lock = dir.join("Cargo.lock");
    let original = fs::read(&lock)?;
    for (label, toml) in candidates(&doc) {
        fs::write(&manifest, &toml)?;
        fs::write(&lock, &original)?;
        let next = match graph(dir, false) {
            Ok(g) => g,
            Err(e) => {
                println!(
                    "skip {label}: {}",
                    e.to_string().lines().nth(1).unwrap_or("resolution failed")
                );
                continue;
            }
        };
        if next.len() >= base.len() {
            println!("no reduction: {label}");
            continue;
        }
        match validate(dir) {
            Ok(()) => {
                println!(
                    "PASS {label}: {} -> {} packages; removed {}",
                    base.len(),
                    next.len(),
                    base.difference(&next)
                        .cloned()
                        .collect::<Vec<_>>()
                        .join(", ")
                );
                if bench {
                    benchmark(dir, &doc.to_string(), &toml, &original)?;
                }
            }
            Err(e) => {
                let msg = e.to_string();
                println!(
                    "reject {label}: {}",
                    msg.lines()
                        .find(|l| l.starts_with("error"))
                        .unwrap_or("validation failed")
                );
            }
        }
    }
    Ok(())
}

fn benchmark(dir: &Path, base: &str, edit: &str, lock: &[u8]) -> Result<()> {
    use std::time::Instant;
    let mut samples = [vec![], vec![]];
    for round in 0..4 {
        for index in [round % 2, 1 - round % 2] {
            fs::write(dir.join("Cargo.toml"), [base, edit][index])?;
            fs::write(dir.join("Cargo.lock"), lock)?;
            graph(dir, false)?;
            let target = tempfile::tempdir()?;
            let arg = target.path().to_str().ok_or("invalid target path")?;
            let start = Instant::now();
            cargo(
                dir,
                &[
                    "test",
                    "--no-run",
                    "--offline",
                    "--locked",
                    "--target-dir",
                    arg,
                ],
            )?;
            samples[index].push(start.elapsed().as_secs_f64());
        }
    }
    let [mut before, mut after] = samples;
    println!("clean test builds (seconds): {before:.3?} -> {after:.3?}");
    fn median(data: &mut [f64]) -> f64 {
        data.sort_by(f64::total_cmp);
        (data[1] + data[2]) / 2.
    }
    let a = median(&mut before);
    let b = median(&mut after);
    println!("median: {a:.3}s -> {b:.3}s ({:+.1}%)", 100. * (b / a - 1.));
    Ok(())
}
#[test]
fn independent_edits() {
    let d="[dependencies]\na='1'\nb={version='2', optional=true}\nc={version='1',default-features=false}\n[dev-dependencies.d]\nversion='3'\nfeatures=['x']\n".parse().unwrap();
    let edits = candidates(&d);
    assert_eq!(edits.len(), 5);
    let last = edits.last().unwrap().1.parse::<DocumentMut>().unwrap();
    assert_eq!(last["dependencies"]["a"].as_str(), Some("1"));
    assert_eq!(
        last["dev-dependencies"]["d"]["features"][0].as_str(),
        Some("x")
    );
    assert_eq!(
        last["dev-dependencies"]["d"]["default-features"].as_bool(),
        Some(false)
    );
    assert!(edits[1].1.contains("default-features = false"));
}
