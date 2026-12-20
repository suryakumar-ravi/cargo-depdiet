# Cargo build experiments

Rust 1.100.1 stable, macOS on Apple Silicon. Sources were published crate archives. Counts include the root and dev dependencies. Each change was checked independently with all targets and all features, followed by default tests. The changes affect development tooling. No production performance or binary size claim follows from these measurements.

| Package | Change tested | Active packages | Clean test build median |
|---|---|---:|---:|
| unicode-segmentation 1.12.0 | Disable Criterion 0.5.1 defaults | 62 → 54 | 11.596 → 10.165 s |
| unicode-segmentation 1.12.0 | Disable QuickCheck 0.7.2 defaults | 62 → 55 | Unmeasured |
| filetime 0.2.25 | Disable tempfile 3.27.0 defaults | 10 → 9 | 2.407 → 2.455 s |

**Criterion is the strongest lead.** Clean test compilation took about 12.3% less time across two pairs. Its defaults include Plotters, Rayon and cargo_bench_support. Review the benchmark workflow before changing those features. QuickCheck's defaults include logging and regex support. The tempfile change removes getrandom, changes random seeding behavior and produced no measurable benefit. Keep its defaults.

## Measurements

Offline, locked cargo test --no-run with an empty target directory each time. Dependency downloads and resolution were outside the timer. Runs alternated which variant went first. The filesystem cache was warm. These small samples do not establish a reliable speedup across machines.

| Trial | Original seconds | Edited seconds |
|---|---|---|
| Criterion, separate two-pair timing harness | 11.503, 11.689 | 10.456, 9.875 |
| tempfile, built-in --bench | 2.422, 2.343, 2.393, 2.524 | 2.475, 2.335, 2.436, 2.551 |

## Other scans

| Project | Active packages | Result |
|---|---:|---|
| ignore 0.4.23 | 14 | No passing reduction |
| pathdiff 0.2.3 | 2 | Removing cfg-if broke tests |
| rustc_version 0.4.1 | 3 | Removing semver or doc-comment failed |
| temp-env 0.3.6 | 20 | Removing Tokio failed |

Baseline exclusions included nightly-only benches in byteorder 1.5.0 and humantime 2.1.0, a failed doctest in dotenvy 0.15.7, and an uncached optional dependency in ryu 1.0.20. Preliminary cargo test runs also failed for csv 1.3.1 and tiny_http 0.12.0. No savings were inferred from failed runs.

## Repeat

From the repository root, these commands download the pinned releases, restore the recorded lockfiles and run the checks. The benchmark option runs four pairs for every passing edit, so expect longer runs than the two-pair Criterion sample.

```sh
sh experiments/run.sh filetime
sh experiments/run.sh unicode-segmentation --bench
```
