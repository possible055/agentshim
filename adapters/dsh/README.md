# dsh-agentshim

`dsh-agentshim` exposes `read`, `grep`, `glob`, `run_program`, `bash`, and `bash_status` as native DSH tools. The plugin loads the platform `agentshim-napi` addon in-process; it does not start `agentshim serve` and has no compatibility fallback.

## Requirements

- Node.js `^22.23.4 || ^24.22.1 || >=26.12.1`.
- Minimum DSH: `0.2.2-rc.5`. The [peer range](./package.json) also supports stable `0.2.x` releases from `0.2.2`, `0.2.3-alpha.3`, and `0.3.0` release candidates from `rc.1` (excluding the final `0.3.0` release).
- Development and CI use DSH `0.3.0-rc.4` with Node.js `26.13.1`. For that DSH release, the shared Node.js range is `^24.22.3 || >=26.13.1`. Standard `web` and `headless` profiles include the tool registry. Custom compositions must mount an official native or PTC root registry.
- A local filesystem provider for the configured root.
- One supported platform: Windows x64 MSVC, macOS ARM64, Linux x64 glibc, or Linux ARM64 glibc.
- Background Bash requires `ctx.jobs` and a job controller.

An unsupported platform, a missing optional native package, a load failure, or an addon API version other than `8` rejects plugin activation.

## Install

Plugins are managed per profile under `$DSH_HOME/profiles/<profile>`. Choose the profile matching your use case (e.g. `web` for the standard Web UI or `headless` for CLI tasks):

```sh
# For DSH Web UI (most common):
dsh plugin --profile web add dsh-agentshim
dsh web --dump-config

# For Headless CLI:
dsh plugin --profile headless add dsh-agentshim
dsh --profile headless --dump-config
```

The entry package exact-pins its platform package. There is no install script or downloaded binary.

## Configuration

```yaml
- id: agentshim
  config:
    root: /absolute/path/to/repo
    toolCallTimeoutMs: 600000
    captureRoot: /absolute/private/artifact/root
    captureMaxBytes: 67108864
    captureCleanup: never
    env:
      AGENTSHIM_BACKGROUND_JOB_TIMEOUT_MAX: '600'
```

| Field | Default | Meaning |
| --- | --- | --- |
| `root` | `process.cwd()` | Plugin activation and configuration context. Each call uses the session's current canonical cwd from DSH `workingDirectory` when available, otherwise its original header cwd. Agents without an effective cwd are left untouched. |
| `env` | `{}` | Child variables layered over DSH's credential-scrubbed parent environment. Set `AGENTSHIM_BASH` to the absolute path of GNU Bash (Git Bash `bash.exe`), a BusyBox-w32 dispatcher (`busybox64u.exe`), an applet-named BusyBox copy (`sh.exe`/`ash.exe`/`bash.exe`), or `brush.exe` on Windows (Brush v0.5.0 or later). `AGENTSHIM_BACKGROUND_JOB_TIMEOUT_MAX` is parsed once at activation after this merge, so config overrides the parent environment. |
| `toolCallTimeoutMs` | `600000` | DSH deadline shelf; values below 600000 are rejected and the process ceiling is 590000 ms. |
| `readScope` | `unrestricted` | `normal` is opt-in for `read`, `grep`, and `glob`; it does not configure process confinement. |
| `captureRoot` | Platform data directory | Private persistent process-artifact root; an explicit value must be absolute. |
| `captureMaxBytes` | `67108864` | Aggregate raw bytes per process call; 1 MiB through 1 GiB. |
| `captureCleanup` | `never` | `never` or cleanup of this Engine's session directory at `session-end`. |

`read`, `grep`, and `glob` use the configured `readScope` (`unrestricted` by default; `normal` is opt-in). Process confinement is not implemented by this plugin: when composed, the plugin delegates exact argv to the official DSH `ctx.sandbox` and `ctx.sandboxPolicy` services, while an absent service preserves the existing unconfined behavior.

Home-prefix `path` inputs to `read`, `grep`, and `glob` follow the installed DSH local filesystem provider, including Windows `~\` expansion when supported. Ordinary paths and glob patterns retain native semantics; expansion does not widen `readScope` or artifact capabilities.

Tool replacements follow the current agent preset. Changing a blank session's preset refreshes its replacements without exposing restricted tools. In DSH 0.3 TypeScript Code Mode, use `inspect(await tools.read({ path: "README.md" }))` inside `run_code`.

## Process and background behavior

Bash accepts an optional `description` for foreground and background commands. If provided, it must contain at least one non-whitespace character.

Bash gets managed variables such as `DSH_SESSION_ID` from DSH's `shellEnv` service for each invocation when that service is mounted.

DSH `working_directory` changes apply to subsequent calls, not already running jobs. Prior per-directory engines stay alive until agent disposal so their jobs and artifacts remain available. Sandbox permissions remain anchored to the original project by DSH policy; changing cwd does not widen them.

Every process call is prepared before DSH sandbox policy wraps the exact argv. `read-only` and `workspace-write` calls use `ctx.sandbox.confine()`; approved `danger-full-access` calls remain one-shot. Confinement failure never retries unconfined.

On Windows, DSH reports partial process confinement. In `workspace-write`, the Windows process backend permits writes in the workspace and private temporary directory. Additional writable roots apply only to DSH filesystem tools such as `write` and `edit`. If Git Bash fails to start inside the DSH sandbox, set `env.AGENTSHIM_BASH` to the absolute path of `busybox64u.exe`.

`run_in_background: true` registers a DSH-owned job. Its public `timeoutMs` is measured from successful spawn; omitted values use `AGENTSHIM_BACKGROUND_JOB_TIMEOUT_MAX` (1800 seconds by default, range 600–14400), and explicit values may only shorten it. Expiry becomes a native `timed_out` outcome and a failed DSH job detail. `bash_status` preserves the DSH snapshot and, after native settlement, exposes exit code, failure, artifacts, `limitExceeded`, official sandbox attribution, and denial/runner-failure flags. Use `job_output`, `job_list`, and `job_kill` for the standard DSH job lifecycle. Plugin unload and owner disposal race through the same first-wins tree owner and wait for process trees, pipes, capture publication, and native threads to settle.

DSH polls background output at its configured `pumpPollMs` interval (150 ms by default in DSH 0.3.0-rc.4) and reads the final bytes before reporting completion. The native reader keeps a 1 MiB window, reports gaps to DSH, and does not consume bytes on read. Raw capture limits and artifact retention are independent of this window.

## PDF images and artifacts

PDF images are validated, routed only to image-capable models, and persisted as DSH attachments. Raw base64 is not stored in the canonical tool value. Code Mode receives deferred attachment context.

Large or non-text process output is published under `captureRoot` as an exact-file capability. Text artifacts support numbered `read` and single-file `grep`. Binary artifacts use `read` with `artifact_offset`, returning base64 pages and `next_artifact_offset`; binary grep is rejected. `glob` cannot enumerate capture storage.

Capture directories are owner-only (`0700`/`0600` on Unix and a verified owner-only DACL on Windows). Manage retention with:

```sh
dsh-agentshim-captures status
dsh-agentshim-captures purge --older-than-days 30
dsh-agentshim-captures purge --all
```

## Development gates

Development, CI, release packaging, and every packed compatibility consumer use Node.js `26.13.1` with pnpm `11.28.7`. Install pnpm separately; the scripts do not require Corepack.

```sh
cargo build --locked -p agentshim-napi
pnpm install --frozen-lockfile
pnpm typecheck
pnpm lint
pnpm test
pnpm build
pnpm test:release-packages
pnpm test:packed
pnpm test:packed:matrix # Linux: pinned DSH versions
pnpm verify:cutover
```

Source/native tests may stage the locally built library through `AGENTSHIM_DSH_NATIVE_DLL`. The packed smoke does not: it fresh-packs and installs the entry plus the current platform package in isolated temporary consumers, then executes a native read through the package export. The Linux matrix uses the exact DSH versions in [test-packed.mjs](./scripts/test-packed.mjs), not every version allowed by the peer range. It verifies package installation, activation, a native read, and background output delivery; it does not run the full adapter test suite against every DSH version. Existing `.tgz` files in this directory are never used as development or release evidence.

## Remove

```sh
# For DSH Web UI:
dsh plugin --profile web remove dsh-agentshim

# For Headless CLI:
dsh plugin --profile headless remove dsh-agentshim
```
