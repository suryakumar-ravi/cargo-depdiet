# cargo-diet

Find single dependency changes that shrink a Rust project's build graph and survive its checks. This is a local prototype. The published crate of the same name is a different tool. Publishing is disabled here.

## Run

With a recent stable Rust toolchain, run these commands from this repository. This keeps the command local to the current shell and avoids replacing another Cargo extension.

```sh
cargo build --locked
export PATH="$PWD/target/debug:$PATH"
cd /path/to/trusted/project
cargo fetch
cargo diet
cargo diet --verify
cargo diet --bench
```

The default report uses the locked, offline Cargo tree. It counts distinct package lines, including the root, build dependencies and dev dependencies on the current host. It groups duplicate versions by package name. Run `cargo fetch` first to resolve missing dependencies and generate a lockfile if needed.

Verification runs in a temporary copy, skipping .git and target directories and refusing symlinks. Use trusted code only. Cargo's offline mode limits Cargo downloads. Tests and build scripts still execute with your user permissions.

1. Check all targets with all features and run the default test suite. A failing baseline stops the scan.
2. Try removing each direct dependency and disabling defaults independently. Restore the manifest and lockfile between edits. Reuse the verification build cache.
3. Recheck and retest only when the default host graph shrinks. A PASS means these checks succeeded. Review behavior, feature combinations and other platforms before accepting an edit.
4. With `--bench`, time four pairs of offline, locked `cargo test --no-run` builds in fresh target directories. The first variant alternates each round. The reported percentage is the change in median wall time. Negative means faster.

For example, to try a reported default-feature change in your own branch, keep any explicit features and add `default-features = false` to the relevant dependency.

```toml
[dev-dependencies]
criterion = { version = "0.5", default-features = false }
```

## Scope

Verification supports standalone packages. Workspace manifests, sibling path dependencies outside the copy, optional dependencies, and platform-specific sections are outside the edit search. Mutually exclusive features or nightly benchmarks can block the baseline. Benchmark binaries are type-checked but their workloads are not run. Dependency counts do not measure binary size. The tool never applies edits to the original manifest.

See [measured results](RESULTS.md). Run `cargo test --locked` and `cargo clippy --all-targets --locked -- -D warnings` for development.

