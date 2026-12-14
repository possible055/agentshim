# AgentShim

English · [简体中文](README.zh-CN.md)

AgentShim lets your coding agent search a project, read source files, PDFs, and Office documents, and run commands in the foreground or background.

| Your client | Install | Configure |
| --- | --- | --- |
| DeepSeek Harness (DSH) | [Native plugin](#dsh) | [Web or headless profile](#dsh) |
| Codex | [MCP server](#install-the-mcp-server) | [`config.toml`](#codex) |
| Cursor | [MCP server](#install-the-mcp-server) | [`mcp.json`](#cursor) |

**Platforms:** Windows x64, Linux x64 or ARM64 (glibc), and macOS on Apple Silicon (compatibility build).

## DSH

DSH loads [`dsh-agentshim`](https://www.npmjs.com/package/dsh-agentshim) directly. **No MCP server or AgentShim executable is required.** Install the plugin once per DSH profile.

**Web UI**

```sh
dsh plugin --profile web add dsh-agentshim
dsh web --dump-config
```

**Headless CLI**

```sh
dsh plugin --profile headless add dsh-agentshim
dsh --profile headless --dump-config
```

**Check:** Look for `name: dsh-agentshim` in the output, then restart DSH with that profile and [try the tools](#try-it).

See the [plugin guide](adapters/dsh/README.md) for DSH and Node.js versions, permissions, and removal.

## Install the MCP server

**Codex and Cursor share one installation.** The server needs Bash at startup. On Windows, install [Git for Windows](https://gitforwindows.org/) for Git Bash or [select another supported shell](#troubleshooting).

Run the [latest stable installer](https://github.com/possible055/agentshim/releases/latest) for your system. It verifies the archive’s SHA-256 checksum before installation.

**Windows x64 · Windows PowerShell 5.1 (`powershell.exe`) or PowerShell 7 (`pwsh.exe`)**

```powershell
& {
    $PSDefaultParameterValues = @{ 'Invoke-WebRequest:UseBasicParsing' = $true }
    [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
    $url = 'https://github.com/possible055/agentshim/releases/latest/download/install.ps1'
    $response = Invoke-WebRequest -Uri $url -ErrorAction Stop
    $script = [Text.Encoding]::UTF8.GetString($response.RawContentStream.ToArray())
    & ([scriptblock]::Create($script))
}
```

**Linux x64 / ARM64 · macOS Apple Silicon**

```sh
installer=$(curl -fsSL https://github.com/possible055/agentshim/releases/latest/download/install.sh) &&
  sh -c "$installer"
```

## Connect your client

**Copy the path** after `Installed agentshim at`. In [Codex](#codex) or [Cursor](#cursor), replace `/absolute/path/to/agentshim` with that path. The client starts AgentShim for you. On Windows, use forward slashes in both formats, for example `C:/Users/Alex/AppData/Local/agentshim/bin/agentshim.exe`.

> **Access:** By default, file tools can read any file your account can access. Append `"--read-scope", "normal"` to `args` to limit reads and searches to the repository and Codex skill/plugin directories. This does **not** sandbox `run_program` or `bash`.

### Codex

Edit `~/.codex/config.toml` for all projects or `.codex/config.toml` in a trusted project. If `[features]` already exists, add the last setting there instead of repeating the header.

```toml
[mcp_servers.agentshim]
command = "/absolute/path/to/agentshim"
args = ["serve", "--client-profile", "codex"]
supports_parallel_tool_calls = true
tool_timeout_sec = 600
env = { CODEX_MCP_PROTOCOL_VERSION = "2026-07-28" }

[features]
mcp_2026_07_28 = true
```

Restart Codex. In the CLI, enter `/mcp` and look for `agentshim`. The [extended examples](config/) also mark the server as required and auto-approve its tools; review those settings before using them.

### Cursor

Edit `~/.cursor/mcp.json` for all projects or `.cursor/mcp.json` in one project. If `mcpServers` already exists, add only the `agentshim` entry alongside your other servers.

```json
{
  "mcpServers": {
    "agentshim": {
      "type": "stdio",
      "command": "/absolute/path/to/agentshim",
      "args": ["serve", "--client-profile", "cursor"]
    }
  }
}
```

Restart Cursor and check that `agentshim` is enabled and connected in MCP settings.

## Try it

Open a project that has a README and ask your agent:

> Use AgentShim’s `glob` to find README files, then use `read` to summarize the top-level README.

| Tool | What you can do |
| --- | --- |
| `glob` | Find files by name or pattern. |
| `grep` | Search file contents with a literal string or a Rust regular expression. |
| `read` | Read text, PDF pages, or Office documents. |
| `run_program` | Run an executable with literal arguments, without a shell. |
| `bash` | Run a shell command now or start a background job. |
| `bash_status` | Check a background job and read the end of its log. |

The MCP server starts in the directory chosen by your client. It treats that directory as the repository root. By default, `grep` and `glob` include files ignored by Git but skip `.git` and common large directories such as `node_modules` and `target`.

## Troubleshooting

**MCP server not connecting?** Run `doctor` from your project. These commands use the default install paths; substitute your own path if you changed it.

**Windows**

```powershell
& "$env:LOCALAPPDATA\agentshim\bin\agentshim.exe" doctor
```

**Linux / macOS**

```sh
"${XDG_DATA_HOME:-$HOME/.local/share}/agentshim/bin/agentshim" doctor
```

Look for `agentshim doctor: ok` and a Bash path. If the check passes, confirm that `command` points to the same executable and that `args` starts with `serve`, not `doctor`.

**Bash not found on Windows?** Set `AGENTSHIM_BASH` in the server's environment to the absolute path of Git Bash, BusyBox-w32, or Brush. Restart the client. See [shell options and limits](#reference) for details.

<details>
<summary>Inspect or clear MCP logs</summary>

Logs are JSONL files named by UTC date, kept for up to 30 days and 512 MiB total.

- Windows: `%LOCALAPPDATA%\agentshim\logs`
- Linux and macOS: `${XDG_STATE_HOME:-$HOME/.local/state}/agentshim/logs`

Run the same executable as above with `logs status` instead of `doctor` to inspect usage or `logs purge` to delete logs. Set `AGENTSHIM_LOG_MODE=all` while reproducing a problem. Logs include identifiers, phases, outcomes, timings, and error classes, but not MCP arguments, search patterns, process arguments, stdin, file contents, or stdout/stderr.

</details>

## Update or build the MCP server

Close clients using AgentShim, rerun the [installer](#install-the-mcp-server), then restart the clients. The stable installer can downgrade a prerelease.

<details>
<summary>Install a specific release or use a custom directory</summary>

Choose a published version from [Releases](https://github.com/possible055/agentshim/releases). In the installation block above, replace only the line that runs the script. For example, to install `0.1.7`:

**PowerShell** — replace the line before the closing `}`:

```powershell
    & ([scriptblock]::Create($script)) -Version 0.1.7
```

**Linux or macOS** — replace the second line:

```sh
  sh -c "$installer" sh --version 0.1.7
```

Versions do not update automatically. To keep a custom path, append `-InstallDir 'D:\Tools\AgentShim'` or `--install-dir "$HOME/bin"` to the corresponding line, using the same directory on each update.

</details>

<details>
<summary>Build from source</summary>

With Rust 1.99.1, run from the repository root:

```sh
cargo build --release --locked
```

Use the absolute path to `target/release/agentshim` (Windows: `target/release/agentshim.exe`) as your client's `command`.

</details>

## Reference

<details>
<summary>Client profiles and read scope</summary>

`--client-profile` sets the output budget shared by simultaneous calls. Each call also has its own limit:

| Layer | Value | Meaning |
| --- | ---: | --- |
| Codex per-item truncation | 10,000 tokens or bytes | Client history cap after `Wall time:` / `Output:` |
| Server content ceiling | 9,872 | 10,000 minus 128 wrapper tokens |
| Per-call ceiling | 8,192 | Both profiles; a single page cannot exceed this currently |
| Burst aggregate | profile default | Remaining budget split across in-flight calls |

| Value | Per-call token ceiling | Default burst tokens |
| --- | ---: | ---: |
| `codex` (default) | 8,192 | 16,384 |
| `cursor` | 8,192 | 32,768 |

`AGENTSHIM_IDLE_TIMEOUT` enables idle shutdown for the `codex` profile. The `cursor` profile always disables the watchdog, but setting an invalid value still fails startup.

**`--read-scope`**

Controls which paths `read`, `grep`, and `glob` may access outside the repository:

| Value | Behavior |
| --- | --- |
| `unrestricted` (default) | Any absolute path readable by the server user. |
| `normal` | Repository paths plus Codex skill/plugin directories. Credentials and history under `.codex` stay inaccessible. |

```toml
args = ["serve", "--client-profile", "codex", "--read-scope", "normal"]
```

`--read-scope` only bounds `read`, `grep`, and `glob`. MCP process tools deliberately remain unrestricted and inherit the filesystem access of the server user; agentshim does not add a process sandbox.

The DSH adapter uses the official DSH `ctx.sandbox` and `ctx.sandboxPolicy` services when they are composed. It passes the prepared, exact argv through that service and never substitutes a second sandbox provider or silently retries an unconfined command after confinement fails.

</details>

<details>
<summary>Detached Bash jobs and Windows arguments</summary>

To run a command in the background over MCP, call `bash` with `detach` and a `log_path` inside the repository. The call returns a `job_id`, process ID, and log path:

```json
{ "command": "cargo test", "detach": true, "log_path": "test.log" }
```

Pass the returned `job_id` to `bash_status` to check the job, exit status, and log tail. Set `tail_bytes` to `0` to omit the log:

```json
{ "job_id": "bash-550e8400-e29b-41d4-a716-446655440000", "tail_bytes": 8192 }
```

To stop the entire process tree, call `bash` again:

```json
{ "action": "terminate", "job_id": "bash-550e8400-e29b-41d4-a716-446655440000" }
```

- Each instance supports up to 16 concurrent background jobs. `timeout_ms` starts at process launch and can only shorten the default set by `AGENTSHIM_BACKGROUND_JOB_TIMEOUT_MAX`.
- The server stops the process tree on timeout (`timed_out`) or when the log exceeds `AGENTSHIM_DETACHED_LOG_BYTES` (`log_quota_exceeded`).
- Each instance retains the last 32 completed jobs with up to 16 KiB of log tail each. Save the ID: there is no list API, and IDs expire on reconnect or restart. You can still use `read` on the log file after the job record expires.

**Windows Bash argument conversion**

Git Bash converts arguments that look like POSIX paths before launching native Windows programs. When slash-style switches such as `robocopy /E` must stay literal, set `msys_argument_conversion` to `disabled`:

```json
{ "command": "robocopy \"$source\" \"$destination\" /E", "msys_argument_conversion": "disabled" }
```

**Brush on Windows**

To use [Brush](https://github.com/reubeno/brush/releases/tag/brush-shell-v0.5.0)
for the `bash` tool, install Brush v0.5.0 or later and set `AGENTSHIM_BASH`
to the absolute path of `brush.exe` before starting AgentShim. For example, in
PowerShell:

```powershell
$env:AGENTSHIM_BASH = 'C:\Tools\brush\brush.exe'
```

Brush is opt-in on Windows. AgentShim skips its startup files and configuration.
Brush uses the inherited `PATH` to locate external tools. The
`msys_argument_conversion` option applies only to Git Bash.

</details>

<details>
<summary>Reading PDF and Office documents</summary>

`read` detects a PDF from its `%PDF-` header, regardless of extension. PDF inputs reject `encoding`, `start_line`, and `line_count`.

| Parameter | Values | Meaning |
| --- | --- | --- |
| `pdf_mode` | `auto` (default), `text`, `image` | `auto`/`text` return page Markdown; `image` renders PNG content blocks. |
| `pages` | `"7"` or `"7-12"` | One page or one continuous range. |
| `pdf_cursor` | opaque token | Replayed verbatim from a previous response. Carries the source version and, when the response stopped inside a page, where to resume in it. |

Page counts bound the work of one call:

| Mode | Without `pages` | Explicit range cap |
| --- | --- | --- |
| `auto`, `text` | first 10 pages | 20 pages |
| `image` | page 1 | 4 pages |

The response tells you how far it got and how to continue. A document that mixes readable and image-only pages is a success: readable pages come back as Markdown, the rest become placeholders. One instance runs at most one structured-document call at a time; a second concurrent PDF or Office call returns a retryable `resource_busy`.

**Office documents**

`read` accepts DOCX, XLSX, PPTX, DOC, XLS, and PPT paths and returns Markdown. The extension selects the Office candidate family, while the ZIP content type or CFB stream signature determines the actual format. Office inputs reject text and PDF parameters. A partial response carries an opaque `office_cursor`; replay it verbatim with the same path. PDF and Office reads share one structured-document slot, so they cannot hold their large memory reservations concurrently.

</details>

<details>
<summary>Environment variables and runtime limits</summary>

| Variable | Default | Description |
| --- | --- | --- |
| `CODEX_MCP_PROTOCOL_VERSION` | — | MCP protocol version advertised to Codex. |
| `AGENTSHIM_IO_WORKERS` | available CPUs, up to `5` on Windows and `4` elsewhere | Worker lanes; 1–16. |
| `AGENTSHIM_FOREGROUND_CALLS` | `16` | Shared per-instance limit for concurrent `read`, `glob`, `grep`, `run_program`, and foreground `bash` calls; 1–32. |
| `AGENTSHIM_DETACHED_CALLS` | `16` | Per-instance live detached `bash` trees; 1–16. |
| `AGENTSHIM_DETACHED_LOG_BYTES` | `67108864` | Per-job detached log termination threshold; 1048576–4294967296. Exceeding it terminates the owned process tree; an in-flight write block may extend the final file past the threshold. |
| `AGENTSHIM_BACKGROUND_JOB_TIMEOUT_MAX` | `1800` | Maximum detached/background Bash runtime in seconds; 600–14400. Omitted job timeouts use this value and explicit timeouts may only shorten it. |
| `AGENTSHIM_OUTPUT_BYTES` | `32000` | Per-call output ceiling in bytes; 4096–262144. |
| `AGENTSHIM_BURST_TOKENS` | profile default | Shared projected model-token budget; 2048–32768. |
| `AGENTSHIM_TOOL_TIMEOUT_SHELF` | `600` | Match the client’s `tool_timeout_sec` in seconds. The server times out 10 seconds earlier; 15–3600. |
| `AGENTSHIM_IDLE_TIMEOUT` | off | Idle shutdown in seconds for the `codex` profile only; 1–86400. Inbound JSON-RPC messages reset the deadline, and active foreground calls or detached trees defer shutdown. |
| `AGENTSHIM_GREP_MEMORY_BYTES` | `268435456` | Per-call hard limit for retained `grep` candidates. |
| `AGENTSHIM_GLOB_MEMORY_BYTES` | `67108864` | Per-call hard limit for retained `glob` matches. |
| `AGENTSHIM_PDF_TEXT_MEMORY_BYTES` | `67108864` | Per-call memory budget for `auto`/`text` PDF reads. |
| `AGENTSHIM_PDF_IMAGE_MEMORY_BYTES` | `100663296` | Per-call memory budget for `image` PDF reads. |
| `AGENTSHIM_WINDOWS_ACTIVE_PROCESS_LIMIT` | off | Optional Windows Job Object active-process hard limit per foreground or detached tree; 1–256. |
| `AGENTSHIM_WINDOWS_JOB_MEMORY_BYTES` | off | Optional Windows Job Object aggregate committed-memory hard limit; 67108864–17179869184. |
| `AGENTSHIM_WINDOWS_PROCESS_MEMORY_BYTES` | off | Optional Windows Job Object per-process committed-memory hard limit; 67108864–17179869184. |
| `AGENTSHIM_BASH` | probed | Absolute path to GNU Bash (Git Bash `bash.exe`), a BusyBox-w32 dispatcher (`busybox64u.exe`), an applet-named BusyBox copy, or `brush.exe` on Windows. In the DSH adapter, set the same key in plugin config `env` to select the shell. |
| `AGENTSHIM_LOG_MODE` | `errors` | One of `off`, `errors`, `all`. |
| `AGENTSHIM_LOG_DIR` | platform default | Override the log directory with an absolute path. |
| `AGENTSHIM_RESPECT_GITIGNORE` | `false` | When `true`, `grep` and `glob` apply `.gitignore` / `.ignore` filters. Omitted `include_ignored` follows this default. Because the caller cannot read this setting, an empty result under active filtering ends with a line recommending `include_ignored=true`. `.git` and `node_modules`, `target`, `.venv`, `venv`, `dist`, `build`, `__pycache__` stay excluded either way. Binary, output-budget, and memory limits still apply. |

The shared 256 MiB runtime memory value is an internal soft reservation target, not a process RSS limit. PDF and search code also enforce their documented per-call limits. Child processes are outside that target; on Windows their optional hard limits are the Job Object settings above.

For the DSH adapter on Windows, the three `AGENTSHIM_WINDOWS_*` Job Object settings above are read from the plugin's explicit `env` configuration as host policy as well as being passed to child processes. The native host does not consult its ambient process environment.

The stdio transport admits at most 256 requests and 16 MiB of serialized request data without completed responses. Exceeding either backlog limit shuts down the instance instead of retaining more handlers. Five seconds without stdout write progress also shuts down the instance so the host can restart it.

The idle watchdog rechecks the activity timestamp after confirming quiescence before it
cancels the existing graceful-shutdown token. A request arriving in the final interval
between that check and cancellation can still race with shutdown; enabling the watchdog
accepts that narrow boundary condition.

</details>

<details>
<summary>Tool contract and error codes</summary>

The versioned cross-adapter contract is [`contracts/tool-contract-v1.json`](contracts/tool-contract-v1.json). The generator also checks in the MCP JSON-Schema projection and DSH parameter/output projection under [`contracts/generated/`](contracts/generated/). Validate every projection with `python3 scripts/generate-contracts.py --check`. MCP keeps legacy error classes in `error.code`; classes with a v1 mapping are normalized in `error.canonicalCode`, while unmapped legacy classes retain their class name.

</details>

## Acknowledgments

- [PDFOxide](https://github.com/yfedoseev/pdf_oxide) — PDF reading backend
- [OfficeOxide](https://github.com/yfedoseev/office_oxide) — source of the selectively derived Office readers
- [Gigatoken](https://github.com/marcelroed/gigatoken) — token counting backend
- [FastCtx](https://github.com/yc-duan/fastctx) — design and benchmarking reference for `read`, `grep`, and `glob`
- [Linux Do](https://linux.do/) — forum community that inspired the initial idea for this project

## License

AgentShim's own code is licensed under [MIT](LICENSE). Third-party components retain their respective licenses and notices.
