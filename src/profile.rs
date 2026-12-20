use crate::{
    Result, cargo,
    project::{manifests, snapshot},
};
use serde_json::{Value, json};
use std::{fs, path::Path, time::Instant};

fn slow_units(html: &str) -> Result<Vec<Value>> {
    let (_, raw) = html
        .split_once("const UNIT_DATA =")
        .ok_or("Cargo timings format unsupported")?;
    let rows = serde_json::Deserializer::from_str(raw)
        .into_iter::<Vec<Value>>()
        .next()
        .ok_or("missing Cargo timings")??;
    let mut units = Vec::new();
    for row in rows {
        if let (Some(name), Some(seconds)) = (row["name"].as_str(), row["duration"].as_f64()) {
            units.push(json!({"name":name,"version":row["version"],"target":row["target"],"seconds":seconds}));
        }
    }
    units.sort_by(|a, b| {
        b["seconds"]
            .as_f64()
            .unwrap()
            .total_cmp(&a["seconds"].as_f64().unwrap())
    });
    if units.is_empty() {
        return Err("no timed units in Cargo report".into());
    }
    Ok(units)
}

pub fn run(root: &Path, json: bool) -> Result<()> {
    let members = manifests(root)?;
    let copy = snapshot(root)?;
    let dir = copy.path();
    if manifests(dir)? != members {
        return Err("workspace changed during copy".into());
    }
    let start = Instant::now();
    let output = cargo(
        dir,
        &[
            "build",
            "--release",
            "--workspace",
            "--locked",
            "--offline",
            "--timings",
            "--message-format=json-render-diagnostics",
        ],
    )?;
    let elapsed = start.elapsed().as_secs_f64();
    let mut binaries = Vec::new();
    for line in output.lines() {
        let Ok(event) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        if event["reason"] == "compiler-artifact"
            && let Some(path) = event["executable"].as_str()
        {
            binaries
                .push(json!({"name":event["target"]["name"],"bytes":fs::metadata(path)?.len()}));
        }
    }
    let units = slow_units(&fs::read_to_string(
        dir.join("target/cargo-timings/cargo-timing.html"),
    )?)?;
    if json {
        println!(
            "{}",
            json!({"event":"profile","wall_seconds":elapsed,"units":units,"binaries":binaries})
        );
    } else {
        println!("Clean release build {elapsed:.2}s. Longest units (parallel times overlap):");
        for unit in units.iter().take(10) {
            println!(
                "  {:>7.2}s  {} {}{}",
                unit["seconds"].as_f64().unwrap(),
                unit["name"].as_str().unwrap(),
                unit["version"].as_str().unwrap_or_default(),
                unit["target"].as_str().unwrap_or_default()
            );
        }
        if binaries.is_empty() {
            println!("No executable targets were built.");
        }
        for bin in binaries {
            println!(
                "  {} bytes  {}",
                bin["bytes"],
                bin["name"].as_str().unwrap_or_default()
            );
        }
    }
    Ok(())
}

#[test]
fn ranks_units_without_executing_report_scripts() {
    let rows = slow_units(
        r#"const UNIT_DATA = [{"name":"a","duration":1},{"name":"b","duration":2}]; junk"#,
    )
    .unwrap();
    assert_eq!(rows[0]["name"], "b");
    assert!(slow_units("invalid").is_err());
}
