# Changelog

## Unreleased

- Rank reachable dependency branches, show active defaults and suggest alternatives for review.
- Profile Cargo release builds and measure executable artifact sizes.
- Apply one verified change with `--fix=ID` and reverse it with `--rollback` in Git checkouts.
- Render a GitHub Actions dependency report for pull requests.

## 1.0.0

- Verify direct dependencies across workspace members, including nondefault members.
- Use fresh copies for each trial and benchmark sample. Reject graph changes that introduce other packages.
- Check all targets with both default features and all features before running default tests.
- Add JSON Lines output, version reporting and strict argument validation.
- Include manifest paths in human-readable trial output. Scripts parsing 0.1 text should migrate to `--json`.

## 0.1.0

Initial release with duplicate detection, standalone dependency trials and paired build timings.
