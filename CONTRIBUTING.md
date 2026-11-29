# Contributing

Issues and pull requests are welcome. For substantial changes, open an issue to discuss the approach first.

## Development

Install the Rust toolchain specified in `rust-toolchain.toml`. Keep changes focused, follow the existing code style, and add or update tests when needed.

Install `cargo-nextest` and run the relevant checks before submitting a pull request:

```console
cargo fmt --all -- --check
cargo clippy --locked --workspace --all-targets --all-features -- -D warnings
cargo nextest run --locked --workspace --retries 2 --flaky-result fail
```

Tests must be isolated and deterministic. A test that passes only after a retry needs to be fixed. CI runs additional checks for affected components.

## Local hooks

To enable the repository's Git hooks, install `uv`, Gitleaks, cargo-nextest, cargo-machete,
cargo-deny, and the DSH adapter's Node.js and pnpm versions. On Windows, use Git for Windows.
Then run:

```console
git config core.hooksPath scripts/hooks
```

Every commit runs Rust formatting, workspace Clippy, and the cognitive-complexity audit.
Every push runs workspace tests, DSH unit tests, and the DSH build. The Rust and DSH
execution checks run on every push to cover deletions and shared fixtures.

## Pull requests

Describe the problem, the change, and how you verified it. Link any related issues and note platform-specific behavior or limitations.

Linux x64 runs the full Rust workspace. Windows x64 and Linux ARM64 also exercise their
native process and filesystem behavior. DSH runs native and packaging checks across its
supported platforms, with composition and end-to-end coverage on Linux x64 and Windows x64.
Long-running soaks, benchmarks, and model evaluations are separate from pull request checks.

### Required checks for `main`

After GitHub shows these check names on both a documentation-only pull request and a pull
request that changes DSH inputs, require them in the `main` branch ruleset and require a pull
request before merging. Select GitHub Actions as the source for each check.

- `Repository quality`
- `Linux x86-64 CI / Validation`
- `Linux ARM64 Core/NAPI CI / Validation`
- `Windows x86-64 CI / Validation`
- `DSH adapter gate`
- `Rust dependency policy`

The DSH gate is emitted even when its expensive checks are skipped for documentation-only
pull requests. Every push to `main` runs the full DSH validation to provide release evidence
for that commit.
