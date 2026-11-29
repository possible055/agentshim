# AgentShim contributor instructions

AgentShim gives coding agents fast, predictable access to files, search, and local processes. Codex and Cursor use the MCP server. DSH uses a native adapter.

## Repository map

- [README.md](README.md) describes supported platforms, client setup, and public tool behavior.
- [src/](src/) owns the CLI and MCP server. [crates/core/](crates/core/) owns shared tool behavior. [crates/napi/](crates/napi/) and [adapters/dsh/](adapters/dsh/) implement the DSH integration.
- [contracts/tool-contract-v1.json](contracts/tool-contract-v1.json) defines the shared tool contract. For contract changes, regenerate the checked-in projections with `python3 scripts/generate-contracts.py` and check them with `python3 scripts/generate-contracts.py --check`.
- [CONTRIBUTING.md](CONTRIBUTING.md) covers local hooks. [.github/workflows/](.github/workflows/) defines CI and release checks.
- Follow the scoped instructions for [release preparation](scripts/AGENTS.md) and [publishing](.github/workflows/AGENTS.md).

## Keep changes simple

- Prefer KISS, then YAGNI, then DRY. Make the smallest change that solves the current problem. Reuse existing paths and types where they fit. Add abstractions, dependencies, or compatibility layers only when the current change needs them.
- Keep shared behavior in the core and client-specific behavior in its adapter. Preserve documented tool behavior, access checks, resource limits, and process cleanup on supported platforms. Surface failures with context. Avoid silent fallbacks and fabricated defaults.
- Use explicit names and straightforward control flow. Do not add inline comments, file-header comments, or doc comments. The sole exception is necessary contract documentation for an externally consumed service interface.
- Keep lint exceptions as narrow as possible. Name the lint and supply a `reason` in `#[expect]` or `#[allow]`. Reuse safe wrappers where possible. For unavoidable `unsafe` code, state the safety invariant in the existing scoped `#[expect(clippy::undocumented_unsafe_blocks, reason = "...")]` pattern.
- Preserve unrelated working-tree changes. Commit, push, or open a pull request only when explicitly requested in the current turn.

## Tests and verification

- Add or change a test only when requested or when it covers a meaningful behavior change or regression that existing checks would miss. Assert observable behavior at the smallest boundary that can catch the failure. Reuse fixtures and helpers, and avoid duplicate coverage of implementation details, types, or formatting.
- Keep tests isolated and deterministic. Wait for a signal or poll with a deadline using `agentshim-test-support`. Do not add fixed sleeps. CI enforces this with `scripts/check-test-sleeps.sh`.
- Run the smallest check that addresses the change's risk. Expand to the affected integration paths when a change crosses a component or platform boundary. Report the checks actually run and what passed, failed, or remained unverified.
- Use the toolchain in [rust-toolchain.toml](rust-toolchain.toml) and run local Rust tasks through Cargo. Launch the CLI with `cargo run -- <command>`.

```sh
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo nextest run --locked --retries 2 --flaky-result fail
```

Narrow Nextest runs with `-p <package>` or a test-name filter. Fix tests that pass only on retry. Use `cargo test --locked --doc` for doctests and `cargo test --locked` when Nextest is unavailable.
