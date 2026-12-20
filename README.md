# DepDiet

[View cargo-depdiet on crates.io](https://crates.io/crates/cargo-depdiet)

Find smaller Rust dependency graphs and measure how they affect clean test builds. DepDiet tries one manifest edit at a time in temporary copies of a standalone package or Cargo workspace. It leaves the original manifests and lockfile alone.

## Quick start

Use a current stable Rust toolchain. Run verification only on trusted code. Build scripts and tests execute with your account's permissions, including access to files, credentials and the network.

```sh
cargo install cargo-depdiet --locked
cd /path/to/workspace
cargo fetch
cargo depdiet
cargo depdiet --verify
cargo depdiet --bench
```

Pass an optional project directory after the command. For a workspace, use its root. Run `cargo depdiet --version` to check the installation.

| Command | Result |
|---|---|
| `cargo depdiet` | Count distinct Cargo tree entries and list dependencies with multiple versions. Requires a current lockfile. |
| `cargo depdiet --verify` | Check the unmodified project, then test individual edits that strictly shrink the graph. |
| `cargo depdiet --bench` | Verify first, then time four paired clean builds per passing edit. |

## Interpret the result

For example, on unicode-segmentation 1.12.0, disabling Criterion defaults reduced the test graph from 62 to 54 packages. Removing Criterion failed because benchmark targets import it.

```toml
[dev-dependencies]
criterion = { version = "0.5", default-features = false }
```

A **PASS** means the edit removed at least one package, added none and passed the checks below. Review the feature tradeoffs before editing your own manifest. In this example the change also disables plotting and parallelism features. Passing edits are independent. Test combinations separately.

See [measured results and raw timings](https://github.com/suryakumar-ravi/cargo-depdiet/blob/master/RESULTS.md). A smaller graph can still take longer to build.

## Verification and scope

1. DepDiet discovers members with Cargo metadata. It copies the project, skipping directories named target and .git. It rejects symbolic links and direct path dependencies outside the workspace. It checks the existing lockfile or resolves one offline in the copy when absent.
2. For each member, DepDiet tries removing direct normal, build and development dependencies and disabling their default features. It skips optional, inherited and platform-specific entries. It does not edit shared workspace dependencies.
3. The default-feature graph includes all workspace members and normal, build and development edges for Cargo's selected target. Counts use distinct package descriptions from Cargo tree. The counts do not measure installed binary size.
4. The baseline and qualifying edits each get a fresh copy. DepDiet runs locked, offline workspace checks for all targets, first with defaults and then with all features, followed by workspace tests with default features. It does not execute benchmark workloads or test every feature or target combination.
5. For timing, DepDiet alternates which variant runs first. It measures wall time for `cargo test --workspace --no-run --offline --locked` with a fresh target directory for each sample. Negative median changes mean faster builds. Resolution and copying are outside the timer. Machine load, shared caches and compiler wrappers can affect results.

Verification can be expensive. Allow space for multiple project copies. Tests that depend on Git metadata, parent-directory configuration, mutually exclusive features, or nightly-only benches may fail the baseline. Cargo runs offline, but a temporary directory is not a security sandbox. Avoid sharing raw build logs from private projects.

## Automation

Append `--json` to any report mode for JSON Lines on stdout. Errors go to stderr. Require a successful exit and a final summary for complete trial reports.

```sh
cargo depdiet --verify --json > depdiet.jsonl
```

- The default report emits a `graph` event with packages and duplicate versions.
- Verification emits a `baseline` event, then `trial` events with manifest, edit, status and detail. Status is one of `passed`, `rejected`, `skipped` (resolution failed) or `unchanged_or_mixed` (no strict reduction).
- A passing trial includes remaining package count and removed entries. In benchmark mode a `benchmark` event follows with the label and two arrays of seconds.
- The `summary` event gives counts of passing and attempted trials. A completed scan exits 0 even if edits were rejected. An invalid invocation, failed baseline or fatal error exits 1.

## Development

Run `cargo fmt --check`, `cargo clippy --locked --all-targets -- -D warnings`, `cargo test --locked` and `cargo package --locked`. The integration tests use local fixture packages. The experiments directory in the repository contains pinned real-project trials.

Licensed under MIT.
