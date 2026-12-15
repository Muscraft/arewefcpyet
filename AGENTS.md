# Agent guidelines

## Before every commit

Run both, and commit only when they pass:

```sh
cargo fmt --check
CARGO_BUILD_WARNINGS=deny cargo +stable clippy --all-targets --locked
```

Use `+stable` so lints match CI.
Run them again after `SNAPSHOTS=overwrite`,
which rewrites inline snapshots in test sources.
