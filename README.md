# DepDiet

[View cargo-depdiet on crates.io](https://crates.io/crates/cargo-depdiet)

Find smaller Rust dependency graphs and measure how they affect clean test builds. DepDiet tries one manifest edit at a time in temporary copies of a standalone package or Cargo workspace. Scans, profiles and trials leave the original manifests and lockfile alone.

[33-project scan comparison](https://github.com/suryakumar-ravi/cargo-depdiet/blob/master/experiments/SCAN.md)

## Quick start

The crates.io 1.0.0 release supports duplicate reports, verification and paired benchmarks. The ranked scan, profiling, patch commands and GitHub Action are available from this branch. To try them in a checkout, run `cargo install --path . --locked` instead of the registry install below.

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
| `cargo depdiet` | Rank the ten largest direct branches and list dependencies with multiple versions. Requires a current lockfile. |
| `cargo depdiet --verify` | Check the unmodified project, then test individual edits that strictly shrink the graph. |
| `cargo depdiet --bench` | Verify first, then time four paired clean builds per passing edit. |
| `cargo depdiet --profile` | Time a clean release build, rank individual Cargo units and list executable sizes in bytes. Requires a current lockfile. |

## Fast scan and profiling

The default command makes one Cargo tree query without compiling. A branch count includes distinct descendants. Shared packages can appear under several direct dependencies. Defaults can be enabled by another dependency. Curated alternatives are prompts for investigation and may differ in functionality, compatibility and speed. JSON includes every direct branch.

Profiling executes a build in a fresh copy. Parallel durations overlap and a single crate can compile more than once. Only executable artifacts are measured. Timing data comes from Cargo's HTML report and its internal format can change. If parsing fails, the command exits with a diagnostic.

## Apply or reverse a verified edit

Run `cargo depdiet --verify` first. Copy the complete edit ID for one passing change. Review the behavior you could lose. Example for a project using Criterion as a development dependency.

```sh
cargo depdiet --fix='Cargo.toml:defaults:dev-dependencies.criterion'
git diff
# To undo before staging or committing
cargo depdiet --rollback
```

Fix mode requires a clean Git root and tracked manifest and lockfile. It rechecks the selected change, then applies a checked Git patch to the working tree. Review the diff before committing. The rollback patch stays in the local Git directory and is tied to the current HEAD. Rollback refuses staged changes or conflicting edits. Do not run concurrent edits or builds during a fix.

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

## GitHub Action

For a Linux runner with Cargo and Python 3, add these steps after checking out your project. Use read-only permissions, no secrets and a committed lockfile. The action installs DepDiet from the pinned revision, fetches dependencies and writes a ranked report to the pull request checks summary. It does not post comments or execute verification trials.

```yaml
permissions:
  contents: read
jobs:
  dependencies:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@d23441a48e516b6c34aea4fa41551a30e30af803
        with:
          persist-credentials: false
      - uses: suryakumar-ravi/cargo-depdiet@2ea6561e3832e9aebb49897426033a5bec92ed4e
        with:
          directory: .
```

## Automation

Append `--json` to any report mode for JSON Lines on stdout. Errors go to stderr. Require a successful exit and a final summary for complete trial reports.

```sh
cargo depdiet --verify --json > depdiet.jsonl
```

- The default report emits a `graph` event with packages, duplicate versions and ranked direct branches.
- Verification emits a `baseline` event, then `trial` events with manifest, edit, id, status and detail. Status is one of `passed`, `rejected`, `skipped` (resolution failed) or `unchanged_or_mixed` (no strict reduction).
- A passing trial includes remaining package count and removed entries. In benchmark mode a `benchmark` event follows with the label and two arrays of seconds.
- A profile emits `profile` with wall_seconds, units and binaries. Successful edits emit `applied` and reversals emit `rollback`.
- The `summary` event gives counts of passing and attempted trials. A completed scan exits 0 even if edits were rejected. An invalid invocation, failed baseline or fatal error exits 1.

## Development

Run `cargo fmt --check`, `cargo clippy --locked --all-targets -- -D warnings`, `cargo test --locked` and `cargo package --locked`. The integration tests use local fixture packages. The experiments directory in the repository contains pinned real-project trials.

Licensed under MIT.
