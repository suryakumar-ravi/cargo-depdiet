# Dependency scan comparison

Across 33 published Rust packages on Apple Silicon, the median project took 151.1 ms to scan with DepDiet. cargo-machete was fastest in this sample. The measurements cover **report latency**. They do not measure build savings, correctness or adoption.

| Tool | Median of project medians | Task |
|---|---:|---|
| cargo-machete 0.10.1 | 20.6 ms | Look for potentially unused direct dependencies |
| DepDiet development build | 151.1 ms | Rank reachable branches and report duplicate versions, active defaults and alternatives |
| cargo-shear 1.14.1 | 159.4 ms | Check for unused and misplaced dependencies |

## Method

[Raw data](scan.csv) contains every project and version. We unpacked registry releases, kept their packaged manifests and fetched dependencies with Cargo 1.100.1. Cargo resolved missing lockfiles at test time. Registry archives can omit repository files or workspace context. Future resolutions may differ.

[The harness](scan.py) performs one warm-up and three timed executions per tool per project, rotating the order. It measures subprocess wall time including startup and JSON output. All 33 projects produced reports with all three tools. These are local measurements with warm caches, normal background activity and no CPU isolation. The sample includes small libraries and larger CLI applications. No network time, verification builds or edit trials are included. The findings columns count tool reports, not confirmed bugs.

## Repeat

Install release binaries for the three tools on PATH. Use the development checkout for DepDiet. Unpack the versions in the CSV in separate directories below a common parent. Run cargo fetch in each directory first.

```sh
cargo install --path . --locked
cargo install cargo-machete --version 0.10.1 --locked
cargo install cargo-shear --version 1.14.1 --locked
python3 experiments/scan.py /path/to/unpacked-projects > local-results.csv
```

## Separate profile

A clean release build of hyperfine 1.19.0 with DepDiet's profile command took 24.35 seconds and produced a 1,100,560-byte executable. Cargo timed the hyperfine binary at 12.54 seconds and one clap_builder unit at 5.90 seconds. These durations can overlap. They show where to investigate, without predicting what an edit would save.
