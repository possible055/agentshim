# AgentShim

[English](README.md) · 简体中文

AgentShim 为编程助手提供六个本地工具，用于搜索项目、阅读源码、PDF 和 Office 文档，以及在前台或后台运行命令。

| 你使用的客户端 | 安装 | 配置 |
| --- | --- | --- |
| DeepSeek Harness (DSH) | [原生插件](#dsh) | [网页或命令行配置](#dsh) |
| Codex | [MCP 服务](#安装-mcp-服务) | [`config.toml`](#codex) |
| Cursor | [MCP 服务](#安装-mcp-服务) | [`mcp.json`](#cursor) |

**支持的平台：** Windows x64、Linux x64 或 ARM64（glibc），以及搭载 Apple Silicon 的 macOS（兼容版）。

## DSH

无需安装 MCP 服务。DSH 直接加载 [`dsh-agentshim`](https://www.npmjs.com/package/dsh-agentshim)。安装好 DSH 后，按使用的配置（profile）选择一组命令。如果两种模式都用，就分别安装。

**网页界面（web）**

```sh
dsh plugin --profile web add dsh-agentshim
dsh web --dump-config
```

**命令行任务（headless）**

```sh
dsh plugin --profile headless add dsh-agentshim
dsh --profile headless --dump-config
```

**检查：** 确认输出中出现 `name: dsh-agentshim`，然后重启对应的 DSH 实例，即可[试用工具](#试用工具)。

有关 DSH 和 Node.js 版本、权限及卸载方式，请参阅[插件指南](adapters/dsh/README.zh-CN.md)。

## 安装 MCP 服务

**Codex 和 Cursor 只需安装一次。** 服务启动时需要 Bash。Windows 用户可以安装 [Git for Windows](https://gitforwindows.org/) 来获取 Git Bash，或[选择其他支持的 shell](#故障排查)。

运行对应系统的命令，下载并运行[最新稳定版安装脚本](https://github.com/possible055/agentshim/releases/latest)。脚本会校验压缩包的 SHA-256。

**Windows x64 · Windows PowerShell 5.1（`powershell.exe`）或 PowerShell 7（`pwsh.exe`）**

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

## 连接客户端

**复制 `Installed agentshim at` 后面的绝对路径**，替换 [Codex](#codex) 或 [Cursor](#cursor) 示例中的 `/absolute/path/to/agentshim`。客户端会自动启动 AgentShim。Windows 用户在两种配置中都可以使用正斜杠，例如 `C:/Users/Alex/AppData/Local/agentshim/bin/agentshim.exe`。

> **访问权限：** 默认情况下，文件工具可以读取当前账户有权访问的任意文件。在 `args` 末尾添加 `"--read-scope", "normal"`，可将读取和搜索范围限制在仓库和 Codex 技能及插件目录。该选项**不会**为 `run_program` 或 `bash` 提供进程沙箱。

### Codex

编辑 `~/.codex/config.toml` 对所有项目生效，或编辑受信任项目中的 `.codex/config.toml`。如果已有 `[features]`，请把最后一项设置合并到原有段落中，不要重复添加段落标题。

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

重启 Codex。在命令行界面输入 `/mcp`，确认列表中出现 `agentshim`。[完整配置示例](config/) 还将服务设为必需，并自动批准工具调用，请先确认这些选项适合你的使用场景。

### Cursor

编辑 `~/.cursor/mcp.json` 对所有项目生效，或编辑项目中的 `.cursor/mcp.json`。如果已有 `mcpServers`，只需在其中加入 `agentshim`，保留其他服务。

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

重启 Cursor，在 MCP 设置中确认 `agentshim` 已启用并连接。

## 试用工具

打开一个包含 README 的项目，向编程助手提出请求：

> 用 AgentShim 的 `glob` 查找 README 文件，再用 `read` 读取根目录的 README 并概括内容。

| 工具 | 用途 |
| --- | --- |
| `glob` | 按文件名或模式查找文件。 |
| `grep` | 用字面字符串或 Rust 正则表达式搜索文件内容。 |
| `read` | 读取文本、PDF 页面或 Office 文档。 |
| `run_program` | 直接运行可执行文件，不通过 shell 解释参数。 |
| `bash` | 在前台运行命令或启动后台任务。 |
| `bash_status` | 检查后台任务状态并读取日志末尾的内容。 |

MCP 服务将客户端指定的启动目录作为仓库根目录。默认情况下，`grep` 和 `glob` 会搜索 Git 忽略的文件，但跳过 `.git`、`node_modules`、`target` 等目录。

## 故障排查

**MCP 服务无法连接？** 在项目目录中运行 `doctor`。以下命令使用默认安装路径，如果更改过安装目录，请替换为实际路径。

**Windows**

```powershell
& "$env:LOCALAPPDATA\agentshim\bin\agentshim.exe" doctor
```

**Linux / macOS**

```sh
"${XDG_DATA_HOME:-$HOME/.local/share}/agentshim/bin/agentshim" doctor
```

确认输出包含 `agentshim doctor: ok` 和 Bash 路径。如果检查通过，请确认配置中的 `command` 指向同一个可执行文件，且 `args` 的第一项是 `serve`，不是 `doctor`。

**Windows 找不到 Bash？** 在服务的环境变量中，将 `AGENTSHIM_BASH` 设为 Git Bash、BusyBox-w32 或 Brush 的绝对路径，然后重启客户端。详见[参考](#参考)。

<details>
<summary>查看或清理 MCP 日志</summary>

日志为按 UTC 日期命名的 JSONL 文件，最多保留 30 天，总量上限为 512 MiB。

- Windows：`%LOCALAPPDATA%\agentshim\logs`
- Linux 和 macOS：`${XDG_STATE_HOME:-$HOME/.local/state}/agentshim/logs`

将上面命令中的 `doctor` 换成 `logs status` 查看用量，或换成 `logs purge` 清理日志。复现问题时可设置 `AGENTSHIM_LOG_MODE=all`。日志记录标识符、执行阶段、结果、耗时和错误类别，不记录 MCP 参数、搜索模式、进程参数、标准输入、文件内容或标准输出和错误输出。

</details>

## 更新或编译 MCP 服务

关闭正在使用 AgentShim 的客户端，重新运行[安装脚本](#安装-mcp-服务)，然后重启客户端。如果已安装预发布版，改装稳定版可能会降级。

<details>
<summary>安装指定版本或自定义安装目录</summary>

在[发布页面](https://github.com/possible055/agentshim/releases)选择已发布的版本。只需替换上方安装命令中运行脚本的那一行。以安装 `0.1.7` 为例：

**PowerShell** — 替换最后一个 `}` 之前的那一行：

```powershell
    & ([scriptblock]::Create($script)) -Version 0.1.7
```

**Linux 或 macOS** — 替换第二行：

```sh
  sh -c "$installer" sh --version 0.1.7
```

安装后不会自动更新。要使用自定义目录，在对应行末尾添加 `-InstallDir 'D:\Tools\AgentShim'` 或 `--install-dir "$HOME/bin"`。每次更新请使用相同的目录。

</details>

<details>
<summary>从源码编译</summary>

使用 Rust 1.99.1，在仓库根目录运行：

```sh
cargo build --release --locked
```

将客户端的 `command` 设为 `target/release/agentshim` 的绝对路径（Windows 为 `target/release/agentshim.exe`）。

</details>

## 参考

<details>
<summary>客户端配置与读取范围</summary>

`--client-profile` 决定并发调用共享的 token 预算。以下限制分别生效：

| 层 | 数值 | 含义 |
| --- | ---: | --- |
| Codex 单条记录 | 10,000 个 token 或字节 | 包含 `Wall time:` 和 `Output:` 的历史记录上限 |
| 服务端内容上限 | 9,872 | 10,000 减去 128 个用于包装输出的 token |
| 单次调用上限 | 8,192 | 两个 profile 均为此值；单页目前不能超过它 |
| 并发调用合计 | 取决于客户端 | 剩余预算在未完成的调用之间均分 |

| 值 | 单次 token 上限 | 默认共享预算（token） |
| --- | ---: | ---: |
| `codex`（默认） | 8,192 | 16,384 |
| `cursor` | 8,192 | 32,768 |

`AGENTSHIM_IDLE_TIMEOUT` 为 `codex` profile 启用空闲关闭。`cursor` profile 始终禁用看门狗，但设为非法值仍会导致启动失败。

**`--read-scope`**

控制 `read`、`grep` 和 `glob` 在仓库外可访问的路径：

| 取值 | 行为 |
| --- | --- |
| `unrestricted`（默认） | 服务用户可读的任意绝对路径。 |
| `normal` | 仓库路径加上 Codex skill/plugin 目录。`.codex` 下的凭据和历史记录仍不可访问。 |

```toml
args = ["serve", "--client-profile", "codex", "--read-scope", "normal"]
```

`--read-scope` 只约束 `read`、`grep` 和 `glob`。MCP 服务不提供进程沙箱。`run_program` 和 `bash` 启动的程序继承服务账户的文件系统权限。DSH 启用官方 `ctx.sandbox` 和 `ctx.sandboxPolicy` 服务时，插件会将完整参数交给这些服务执行，不会在沙箱失败后绕过限制重试。

</details>

<details>
<summary>后台 Bash 任务与 Windows 参数</summary>

通过 MCP 调用 `bash` 时，设置 `detach` 并指定仓库内的 `log_path`。输出会写入日志，调用立即返回当前实例的 `job_id`、进程 ID 和日志路径：

```json
{ "command": "cargo test", "detach": true, "log_path": "test.log" }
```

把返回的 `job_id` 传给 `bash_status`，查看任务状态、主进程退出码和日志末尾的内容。将 `tail_bytes` 设为 `0` 可省略日志内容：

```json
{ "job_id": "bash-550e8400-e29b-41d4-a716-446655440000", "tail_bytes": 8192 }
```

通过 `bash` 终止整个任务进程树：

```json
{ "action": "terminate", "job_id": "bash-550e8400-e29b-41d4-a716-446655440000" }
```

- 每个实例最多同时运行 16 个后台任务。`timeout_ms` 从进程树启动成功时算起，默认使用 `AGENTSHIM_BACKGROUND_JOB_TIMEOUT_MAX`，只能调短。
- 超时或日志超过 `AGENTSHIM_DETACHED_LOG_BYTES` 时，服务会终止整个进程树，分别记录 `timed_out` 或 `log_quota_exceeded`。
- 每个实例保留最近 32 个已结束任务的记录，每条最多保留日志末尾 16 KiB。重新连接或重启后 ID 失效，也没有列出任务的接口。记录过期不会删除日志，仍可用 `read` 读取。

**Windows Bash 参数转换**

Git Bash 在启动 Windows 原生程序前，会转换看起来像 POSIX 路径的参数。当 `robocopy /E` 等斜杠式选项必须保持字面值时，将 `msys_argument_conversion` 设为 `disabled`：

```json
{ "command": "robocopy \"$source\" \"$destination\" /E", "msys_argument_conversion": "disabled" }
```

**Windows 上的 Brush**

安装 [Brush 0.5.0](https://github.com/reubeno/brush/releases/tag/brush-shell-v0.5.0) 或更高版本，在启动 AgentShim 前将 `AGENTSHIM_BASH` 设为 `brush.exe` 的绝对路径。例如，在 PowerShell 中运行：

```powershell
$env:AGENTSHIM_BASH = 'C:\Tools\brush\brush.exe'
```

AgentShim 不会自动选择 Brush，也不会读取其启动文件和配置。Brush 根据继承的 `PATH` 查找外部工具。`msys_argument_conversion` 只适用于 Git Bash。

</details>

<details>
<summary>读取 PDF 和 Office 文档</summary>

`read` 依据 `%PDF-` 头识别 PDF，与扩展名无关。PDF 输入会拒绝 `encoding`、`start_line` 与 `line_count`。

| 参数 | 取值 | 含义 |
| --- | --- | --- |
| `pdf_mode` | `auto`（默认）、`text`、`image` | `auto`/`text` 返回页面 Markdown；`image` 渲染 PNG 内容块。 |
| `pages` | `"7"` 或 `"7-12"` | 单页或一段连续范围。 |
| `pdf_cursor` | 不透明 token | 原样回传上一轮响应给出的值。它同时携带来源版本，以及响应停在页内时的续读位置。 |

页数限制的是一次调用的工作量：

| 模式 | 未指定 `pages` | 明确范围上限 |
| --- | --- | --- |
| `auto`、`text` | 前 10 页 | 20 页 |
| `image` | 第 1 页 | 4 页 |

响应会说明读取进度和续读方式。如果 PDF 同时包含可提取文字的页面和纯图片页面，文字页返回 Markdown，纯图片页显示占位符。

**Office 文档**

`read` 可将 DOCX、XLSX、PPTX、DOC、XLS 和 PPT 转为 Markdown。扩展名用于筛选候选格式，实际格式由 ZIP 内容类型或 CFB 数据流签名确认。Office 文档不接受文本和 PDF 参数。若响应包含 `office_cursor`，请使用相同路径并原样传回游标以继续读取。

每个实例同时只能读取一份 PDF 或 Office 文档。并发读取其他文档会返回 `resource_busy`，请在前一次调用结束后重试。

</details>

<details>
<summary>环境变量和运行限制</summary>

| 变量 | 默认值 | 说明 |
| --- | --- | --- |
| `CODEX_MCP_PROTOCOL_VERSION` | — | 向 Codex 声明的 MCP 协议版本。 |
| `AGENTSHIM_IO_WORKERS` | 可用 CPU 数，Windows 最多 `5`，其他平台最多 `4` | 工作通道数；1–16。 |
| `AGENTSHIM_FOREGROUND_CALLS` | `16` | 每个实例共享的 `read`、`glob`、`grep`、`run_program` 及前台 `bash` 并行上限；1–32。 |
| `AGENTSHIM_DETACHED_CALLS` | `16` | 每个实例存活中的 后台 `bash` 进程树数量；1–16。 |
| `AGENTSHIM_DETACHED_LOG_BYTES` | `67108864` | 单个后台任务日志的终止阈值，范围 1048576–4294967296 字节；超过后终止进程树，进行中的写入块可能使文件略大于阈值。 |
| `AGENTSHIM_BACKGROUND_JOB_TIMEOUT_MAX` | `1800` | 后台 Bash 的最长运行时间（秒）；600–14400。省略的 任务超时时间 使用此值，指定值只能缩短运行时间。 |
| `AGENTSHIM_OUTPUT_BYTES` | `32000` | 每次调用的输出上限（字节）；4096–262144。 |
| `AGENTSHIM_BURST_TOKENS` | profile 默认值 | 共用的预估模型 token 预算；2048–32768。 |
| `AGENTSHIM_TOOL_TIMEOUT_SHELF` | `600` | 设为与客户端 `tool_timeout_sec` 相同的秒数。服务提前 10 秒超时；15–3600。 |
| `AGENTSHIM_IDLE_TIMEOUT` | 关闭 | 仅 `codex` profile 的空闲关闭秒数；1–86400。入站 JSON-RPC 消息重置计时器，活跃的前台调用或后台进程树会推迟关闭。 |
| `AGENTSHIM_GREP_MEMORY_BYTES` | `268435456` | 每次 `grep` 调用保留候选项目的内存硬上限。 |
| `AGENTSHIM_GLOB_MEMORY_BYTES` | `67108864` | 每次 `glob` 调用保留匹配项目的内存硬上限。 |
| `AGENTSHIM_PDF_TEXT_MEMORY_BYTES` | `67108864` | `auto`/`text` 模式 PDF 读取的每次调用内存预算。 |
| `AGENTSHIM_PDF_IMAGE_MEMORY_BYTES` | `100663296` | `image` 模式 PDF 读取的每次调用内存预算。 |
| `AGENTSHIM_WINDOWS_ACTIVE_PROCESS_LIMIT` | 关闭 | 可选的 Windows Job Object 每棵前台或后台进程树的活动进程数上限；1–256。 |
| `AGENTSHIM_WINDOWS_JOB_MEMORY_BYTES` | 关闭 | 可选的 Windows Job Object 已提交内存总量上限；67108864–17179869184。 |
| `AGENTSHIM_WINDOWS_PROCESS_MEMORY_BYTES` | 关闭 | 可选的 Windows Job Object 单个进程的已提交内存上限；67108864–17179869184。 |
| `AGENTSHIM_BASH` | 自动探测 | GNU Bash 的绝对路径。Windows 上也可指定 Git Bash 的 `bash.exe`、BusyBox-w32 的 `busybox64u.exe`、以小程序名称命名的 BusyBox 副本或 `brush.exe`。DSH 用户可在插件配置的 `env` 中设置同名变量。 |
| `AGENTSHIM_LOG_MODE` | `errors` | 取值 `off`、`errors`、`all` 之一。 |
| `AGENTSHIM_LOG_DIR` | 平台默认 | 用绝对路径覆盖日志目录。 |
| `AGENTSHIM_RESPECT_GITIGNORE` | `false` | 设为 `true` 时，`grep` 与 `glob` 才套用 `.gitignore`／`.ignore`。省略 `include_ignored` 时跟随此默认值。由于调用方读不到这项设定，过滤生效且结果为空时，响应末尾会附上一行建议改用 `include_ignored=true`。`.git` 以及 `node_modules`、`target`、`.venv`、`venv`、`dist`、`build`、`__pycache__` 无论开关都排除。二进制文件过滤、输出预算和内存限制仍然生效。 |

共享的 256 MiB 运行时内存值是内部软预留目标，并非进程 RSS 限制。PDF 和搜索代码还执行各自的单次调用限制；子进程不计入该目标，Windows 可通过上述 Job Object 设置硬限制。

在 Windows 上，DSH 插件只从显式配置的 `env` 读取上述三个 `AGENTSHIM_WINDOWS_*` 变量，用于设置 Job Object 限制并传给子进程。插件不会从宿主进程的环境中读取这些限制。

stdio 传输最多容纳 256 个未完成请求及 16 MiB 序列化请求数据；超过任一上限会关闭实例。stdout 连续 5 秒无法写入也会关闭实例。

空闲看门狗在确认静默后会再次复核活动时间戳，然后才取消既有的优雅关闭 token。在这次复核与取消之间的最后窗口内到达的请求，仍可能与关闭发生竞态；启用看门狗即接受这一狭窄的边界条件。

</details>

<details>
<summary>工具规范与错误代码</summary>

各客户端共用的工具规范见 [`contracts/tool-contract-v1.json`](contracts/tool-contract-v1.json)。生成器还维护 [`contracts/generated/`](contracts/generated/) 中的 MCP JSON Schema 和 DSH 参数／输出投影；可用 `python3 scripts/generate-contracts.py --check` 验证。MCP 在 `error.code` 中保留原有的错误类别，`error.canonicalCode` 使用 v1 对应的类别；没有映射时保留原名。

</details>

## 致谢

- [PDFOxide](https://github.com/yfedoseev/pdf_oxide) — PDF 读取后端
- [OfficeOxide](https://github.com/yfedoseev/office_oxide) — Office 选择性衍生读取器的来源
- [Gigatoken](https://github.com/marcelroed/gigatoken) — token 计数后端
- [FastCtx](https://github.com/yc-duan/fastctx) — `read`、`grep` 与 `glob` 的设计与基准参考
- [Linux Do](https://linux.do/) — 启发本项目最初构想的论坛社区

## 许可证

AgentShim 自有代码采用 [MIT](LICENSE) 许可证；第三方组件保留各自的许可证和声明。
