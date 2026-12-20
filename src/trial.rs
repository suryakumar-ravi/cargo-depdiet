use crate::{Result, cargo, graph};
use serde_json::json;
use std::{fs, path::Path};
use toml_edit::{DocumentMut, InlineTable, Item, value};

use crate::project::{manifests, snapshot};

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
    for flags in [
        &["--workspace", "--all-targets"][..],
        &["--workspace", "--all-targets", "--all-features"][..],
    ] {
        let mut args = vec!["check", "--offline", "--locked"];
        args.extend(flags);
        cargo(dir, &args)?;
    }
    cargo(dir, &["test", "--offline", "--locked", "--workspace"])?;
    Ok(())
}

pub fn run(source: &Path, bench: bool, json: bool, fix: Option<&str>) -> Result<()> {
    let files = manifests(source)?;
    let pristine = snapshot(source)?;
    let root = pristine.path();
    if manifests(root)? != files {
        return Err("workspace changed during copy".into());
    }
    let base = graph(root, root.join("Cargo.lock").exists())?;
    let baseline = snapshot(root)?;
    validate(baseline.path()).map_err(|e| format!("baseline failed: {e}"))?;
    drop(baseline);
    if json {
        println!("{}", json!({"event":"baseline","packages":base.len()}));
    } else {
        println!("baseline passed ({} packages)", base.len());
    }
    let mut passed = 0;
    let mut tried = 0;
    for relative in files {
        let doc = fs::read_to_string(root.join(&relative))?.parse::<DocumentMut>()?;
        for (label, toml) in candidates(&doc) {
            let id = format!(
                "{}:{}",
                relative
                    .to_string_lossy()
                    .replace(std::path::MAIN_SEPARATOR, "/"),
                label
                    .replace("disable defaults ", "defaults:")
                    .replace("remove ", "remove:")
            );
            if fix.is_some_and(|s| s != id) {
                continue;
            }
            tried += 1;
            let emit = |status: &str, detail: serde_json::Value| {
                if json {
                    println!(
                        "{}",
                        json!({"event":"trial","id":id,"manifest":relative,"edit":label,"status":status,"detail":detail})
                    );
                }
            };
            let label = format!("{}: {label}", relative.display());
            let trial = snapshot(root)?;
            let dir = trial.path();
            fs::write(dir.join(&relative), &toml)?;
            let next = match graph(dir, false) {
                Ok(g) => g,
                Err(e) => {
                    emit("skipped", json!(reason(&e.to_string())));
                    if !json {
                        println!("skip {label}: {}", reason(&e.to_string()));
                    }
                    continue;
                }
            };
            if next.len() >= base.len() || !next.is_subset(&base) {
                emit("unchanged_or_mixed", json!(next.len()));
                if !json {
                    println!("no strict reduction: {label}");
                }
                continue;
            }
            let lock = fs::read(dir.join("Cargo.lock"))?;
            match validate(dir) {
                Ok(()) => {
                    passed += 1;
                    let removed = base.difference(&next).cloned().collect::<Vec<_>>();
                    emit("passed", json!({"remaining":next.len(),"removed":removed}));
                    if !json {
                        println!(
                            "PASS {label}: {} -> {} packages; removed {}",
                            base.len(),
                            next.len(),
                            removed.join(", ")
                        );
                    }
                    if fix.is_some() {
                        crate::fix::install(source, root, &relative, &toml, &lock)?;
                        if json {
                            println!("{}", json!({"event":"applied","id":id}));
                        } else {
                            println!(
                                "Applied one patch. Review git diff or run cargo depdiet --rollback."
                            );
                        }
                    } else if !json {
                        println!("    Apply with --fix={id}");
                    }
                    if bench {
                        benchmark(root, &relative, &toml, json, &label)?;
                    }
                }
                Err(e) => {
                    emit("rejected", json!(reason(&e.to_string())));
                    if !json {
                        println!("reject {label}: {}", reason(&e.to_string()))
                    }
                }
            }
        }
    }
    if fix.is_some() && passed == 0 {
        return Err("selected edit was not found or did not pass verification".into());
    }
    if json {
        println!(
            "{}",
            json!({"event":"summary","passed":passed,"tried":tried})
        );
    } else {
        println!("{passed} passing reductions from {tried} independent trials");
    }
    Ok(())
}

fn reason(message: &str) -> &str {
    message
        .lines()
        .find(|line| line.starts_with("error"))
        .unwrap_or("Cargo validation failed")
}

fn benchmark(root: &Path, relative: &Path, edit: &str, json: bool, label: &str) -> Result<()> {
    use std::time::Instant;
    let mut samples = [vec![], vec![]];
    for round in 0..4 {
        for index in [round % 2, 1 - round % 2] {
            let copy = snapshot(root)?;
            let dir = copy.path();
            if index == 1 {
                fs::write(dir.join(relative), edit)?;
            }
            graph(dir, false)?;
            let start = Instant::now();
            cargo(
                dir,
                &["test", "--workspace", "--no-run", "--offline", "--locked"],
            )?;
            samples[index].push(start.elapsed().as_secs_f64());
        }
    }
    let [mut before, mut after] = samples;
    if json {
        println!(
            "{}",
            json!({"event":"benchmark","label":label,"before_seconds":before,"after_seconds":after})
        );
    } else {
        println!("clean test builds (seconds): {before:.3?} -> {after:.3?}");
    }
    fn median(data: &mut [f64]) -> f64 {
        data.sort_by(f64::total_cmp);
        (data[1] + data[2]) / 2.
    }
    let a = median(&mut before);
    let b = median(&mut after);
    if !json {
        println!("median: {a:.3}s -> {b:.3}s ({:+.1}%)", 100. * (b / a - 1.));
    }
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
