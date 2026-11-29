use super::common::session::TestSession;
use super::*;

pub(super) struct Session {
    transport: TestSession,
    next_id: u64,
}

impl Session {
    pub(super) fn start() -> Self {
        Self {
            transport: TestSession::start(),
            next_id: 1,
        }
    }

    pub(super) fn start_bash_soak() -> Self {
        Self {
            transport: TestSession::builder()
                .detached_calls(16)
                .burst_tokens(32_768)
                .spawn(),
            next_id: 1,
        }
    }

    pub(super) fn pid(&self) -> u32 {
        self.transport.pid()
    }

    pub(super) fn discover(&mut self) {
        let response = self.request("server/discover", Map::new());
        assert_eq!(response["result"]["capabilities"], json!({ "tools": {} }));
    }

    pub(super) fn call_tool(
        &mut self,
        name: &'static str,
        arguments: Value,
    ) -> Result<Value, ToolCallFailure> {
        let mut params = Map::new();
        params.insert("name".to_owned(), json!(name));
        params.insert("arguments".to_owned(), arguments);
        let id = self.send_request("tools/call", params);
        let response = self.receive(id);
        if response["result"]["isError"] == false && response["result"]["resultType"] == "complete"
        {
            Ok(response)
        } else {
            Err(ToolCallFailure::from_response(name, id, response))
        }
    }

    pub(super) fn call_tool_with_burst_backoff(
        &mut self,
        name: &'static str,
        arguments: Value,
    ) -> Result<Value, ToolCallFailure> {
        let deadline = Instant::now() + Duration::from_secs(10);
        let mut retry_at = Instant::now();
        agentshim_test_support::poll::poll_until(
            deadline,
            "the tool output budget to reset",
            || {
                if Instant::now() < retry_at {
                    return None;
                }
                let result = self.call_tool(name, arguments.clone());
                if let Err(error) = &result
                    && error.code == "output_budget"
                    && error.details["reason"] == "burst_limit"
                    && error.response["result"]["structuredContent"]["error"]["retryable"] == true
                    && let Some(delay_ms) = error.details["retry_after_ms"].as_u64()
                    && delay_ms > 0
                    && let Some(next_attempt) =
                        Instant::now().checked_add(Duration::from_millis(delay_ms))
                    && next_attempt < deadline
                {
                    retry_at = next_attempt;
                    return None;
                }
                Some(result)
            },
        )
    }

    pub(super) fn send_tool(&mut self, name: &str, arguments: Value) -> u64 {
        let mut params = Map::new();
        params.insert("name".to_owned(), json!(name));
        params.insert("arguments".to_owned(), arguments);
        self.send_request("tools/call", params)
    }

    pub(super) fn request(&mut self, method: &str, params: Map<String, Value>) -> Value {
        let id = self.send_request(method, params);
        self.receive(id)
    }

    pub(super) fn send_request(&mut self, method: &str, mut params: Map<String, Value>) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        params.insert("_meta".to_owned(), modern_meta());
        let message = json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": method,
            "params": params,
        });
        self.transport.send(&message);
        id
    }

    pub(super) fn receive(&mut self, id: u64) -> Value {
        let response = self.receive_any();
        assert_eq!(response["id"], id);
        response
    }

    pub(super) fn receive_any(&mut self) -> Value {
        self.transport.receive()
    }

    pub(super) fn close(self) -> SessionExit {
        let status = self.transport.shutdown();
        SessionExit {
            success: status.success(),
            status: status.to_string(),
        }
    }
}

#[derive(serde::Serialize)]
pub(super) struct SessionExit {
    pub(super) success: bool,
    pub(super) status: String,
}

#[derive(Debug)]
pub(super) struct ToolCallFailure {
    pub(super) tool: &'static str,
    pub(super) request_id: u64,
    pub(super) code: String,
    pub(super) details: Value,
    pub(super) response: Value,
}

impl ToolCallFailure {
    pub(super) fn from_response(tool: &'static str, request_id: u64, response: Value) -> Self {
        let code = response["result"]["structuredContent"]["error"]["code"]
            .as_str()
            .unwrap_or("unexpected_tool_response")
            .to_owned();
        let details = response["result"]["structuredContent"]["error"]["details"].clone();
        Self {
            tool,
            request_id,
            code,
            details,
            response,
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct ResourceSample {
    pub(super) memory_bytes: u64,
    pub(super) virtual_memory_bytes: Option<u64>,
    pub(super) resource_count: u64,
    pub(super) threads: u64,
}

pub(super) struct Sample {
    pub(super) resources: ResourceSample,
    pub(super) descendants: Vec<u32>,
}

pub(super) struct Artifact {
    pub(super) writer: BufWriter<File>,
    pub(super) path: PathBuf,
}

impl Artifact {
    pub(super) fn create() -> Self {
        let path = output_path();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("create soak artifact directory");
        }
        let writer = BufWriter::new(File::create(&path).expect("create soak artifact"));
        Self { writer, path }
    }

    pub(super) fn write(&mut self, value: &Value) {
        serde_json::to_writer(&mut self.writer, value).expect("write soak record");
        self.writer
            .write_all(b"\n")
            .expect("write record delimiter");
        self.writer.flush().expect("flush soak record");
    }
}

pub(super) fn modern_meta() -> Value {
    json!({
        "io.modelcontextprotocol/protocolVersion": "2026-07-28",
        "io.modelcontextprotocol/clientInfo": {
            "name": "agentshim-resource-soak",
            "version": "1.0.0",
        },
        "io.modelcontextprotocol/clientCapabilities": {},
    })
}

pub(super) fn output_path() -> PathBuf {
    if let Some(path) = env::var_os("AGENTSHIM_SOAK_OUTPUT") {
        return PathBuf::from(path);
    }
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("target")
        .join("resource-soak")
        .join(format!("{}-mixed.jsonl", env::consts::OS))
}

pub(super) fn command_output(program: &str, args: &[&str]) -> String {
    match Command::new(program).args(args).output() {
        Ok(output) => String::from_utf8_lossy(&output.stdout).trim().to_owned(),
        Err(error) => format!("unavailable: {error}"),
    }
}

pub(super) fn runner_image() -> String {
    if let Ok(image) = env::var("AGENTSHIM_SOAK_RUNNER_IMAGE") {
        return image;
    }
    match (env::var("ImageOS"), env::var("ImageVersion")) {
        (Ok(os), Ok(version)) => format!("{os}-{version}"),
        _ => local_runner_image(),
    }
}

#[cfg(windows)]
pub(super) fn local_runner_image() -> String {
    format!("local-{}", command_output("cmd", &["/c", "ver"]))
}

#[cfg(unix)]
pub(super) fn local_runner_image() -> String {
    fs::read_to_string("/etc/os-release")
        .ok()
        .and_then(|contents| {
            contents.lines().find_map(|line| {
                line.strip_prefix("PRETTY_NAME=")
                    .map(|value| value.trim_matches('"').to_owned())
            })
        })
        .unwrap_or_else(|| format!("local-{}", env::consts::OS))
}

pub(super) fn iteration_count() -> usize {
    match env::var("AGENTSHIM_SOAK_ITERATIONS") {
        Ok(value) => value
            .parse::<usize>()
            .expect("AGENTSHIM_SOAK_ITERATIONS must be a positive integer"),
        Err(_) if env::var_os("AGENTSHIM_SOAK_EXTENDED").is_some() => EXTENDED_ITERATIONS,
        Err(_) => DEFAULT_ITERATIONS,
    }
}

pub(super) fn warm_up_count(iterations: usize) -> usize {
    match env::var("AGENTSHIM_SOAK_WARM_UP") {
        Ok(value) => value
            .parse::<usize>()
            .expect("AGENTSHIM_SOAK_WARM_UP must be an integer"),
        Err(_) => (iterations / 5).clamp(1, 100),
    }
}

pub(super) fn wait_for_next_burst_epoch(
    iteration: usize,
    iterations: usize,
    sessions: &mut [Session],
) {
    if iteration < iterations {
        agentshim_test_support::poll::hold_until(
            Instant::now() + Duration::from_millis(BURST_QUIET_MS),
            "a server exited before the next burst epoch",
            || {
                sessions.iter_mut().all(|session| {
                    session
                        .transport
                        .child
                        .try_wait()
                        .expect("poll server")
                        .is_none()
                })
            },
        );
    }
}

pub(super) fn run_mixed_cycle(session: &mut Session) -> Result<Value, ToolCallFailure> {
    let read = session.call_tool("read", json!({ "path": "Cargo.toml", "line_count": 12 }))?;
    let glob = session.call_tool(
        "glob",
        json!({ "path": "src", "pattern": "**/*.rs", "limit": 20 }),
    )?;
    let grep = session.call_tool(
        "grep",
        json!({
            "path": "src",
            "pattern": "agentshim",
            "glob": "*.rs",
            "limit": 20,
        }),
    )?;
    let process = session.call_tool(
        "run_program",
        json!({
            "program": "cargo",
            "args": ["--version"],
            "cwd": env!("CARGO_MANIFEST_DIR"),
            "timeout_ms": 30_000,
        }),
    )?;
    let process_text = process["result"]["content"][0]["text"]
        .as_str()
        .expect("process text");
    if !process_text.contains("Exit code: 0") {
        return Err(ToolCallFailure {
            tool: "run_program",
            request_id: process["id"].as_u64().expect("numeric request ID"),
            code: "unexpected_process_output".to_owned(),
            details: Value::Null,
            response: process,
        });
    }

    Ok(json!({
        "read": outcome(&read),
        "glob": outcome(&glob),
        "grep": outcome(&grep),
        "run_program": outcome(&process),
    }))
}

pub(super) fn outcome(response: &Value) -> &'static str {
    if response["result"]["isError"] == false && response["result"]["resultType"] == "complete" {
        "complete"
    } else {
        "unexpected"
    }
}

pub(super) fn median(mut values: Vec<u64>) -> f64 {
    values.sort_unstable();
    let middle = values.len() / 2;
    if values.len().is_multiple_of(2) {
        f64::midpoint(
            metric_as_f64(values[middle - 1]),
            metric_as_f64(values[middle]),
        )
    } else {
        metric_as_f64(values[middle])
    }
}

pub(super) fn slope(values: &[u64]) -> f64 {
    let count = f64::from(u32::try_from(values.len()).expect("bounded sample count"));
    let mean_x = (count - 1.0) / 2.0;
    let mean_y = values
        .iter()
        .map(|value| metric_as_f64(*value))
        .sum::<f64>()
        / count;
    let mut numerator = 0.0;
    let mut denominator = 0.0;
    for (index, value) in values.iter().enumerate() {
        let x = f64::from(u32::try_from(index).expect("bounded sample index")) - mean_x;
        numerator += x * (metric_as_f64(*value) - mean_y);
        denominator += x * x;
    }
    if denominator == 0.0 {
        0.0
    } else {
        numerator / denominator
    }
}

pub(super) fn metric_as_f64(value: u64) -> f64 {
    #[allow(
        clippy::cast_precision_loss,
        reason = "resource metrics remain far below f64 exact integer range on supported runners"
    )]
    let value = value as f64;
    value
}

pub(super) fn metric_summary(
    samples: &[ResourceSample],
    select: fn(&ResourceSample) -> u64,
) -> Value {
    let values = samples.iter().map(select).collect::<Vec<_>>();
    let window = (values.len() / 2).clamp(1, 10);
    json!({
        "first_window_median": median(values[..window].to_vec()),
        "last_window_median": median(values[values.len() - window..].to_vec()),
        "least_squares_slope_per_iteration": slope(&values),
        "window_size": window,
    })
}

pub(super) fn sustained_tail_growth(
    samples: &[ResourceSample],
    select: fn(&ResourceSample) -> u64,
) -> bool {
    const MIN_NET_GROWTH: u64 = 3;
    const MIN_SLOPE_PER_ITERATION: f64 = 0.25;

    let tail_count = samples.len().min(10);
    if tail_count < 4 {
        return false;
    }
    let values = samples[samples.len() - tail_count..]
        .iter()
        .map(select)
        .collect::<Vec<_>>();
    let positive_steps = values.windows(2).filter(|pair| pair[1] > pair[0]).count();
    let required_positive_steps = (values.len() - 1).div_ceil(2);
    values.last().expect("tail value").saturating_sub(values[0]) >= MIN_NET_GROWTH
        && slope(&values) >= MIN_SLOPE_PER_ITERATION
        && positive_steps >= required_positive_steps
}

#[cfg(unix)]
pub(super) mod platform {
    use std::{collections::BTreeMap, fs, io};

    use super::{ResourceSample, Sample};

    pub const MEMORY_KIND: &str = "rss";
    pub const RESOURCE_KIND: &str = "file_descriptors";

    pub fn sample(server_pid: u32) -> io::Result<Sample> {
        let status = fs::read_to_string(format!("/proc/{server_pid}/status"))?;
        let memory_bytes = status_value(&status, "VmRSS:")? * 1_024;
        let virtual_memory_bytes = status_value(&status, "VmSize:")? * 1_024;
        let threads = status_value(&status, "Threads:")?;
        let resource_count = fs::read_dir(format!("/proc/{server_pid}/fd"))?.count() as u64;
        let descendants = descendant_pids(server_pid)?;
        Ok(Sample {
            resources: ResourceSample {
                memory_bytes,
                virtual_memory_bytes: Some(virtual_memory_bytes),
                resource_count,
                threads,
            },
            descendants,
        })
    }

    fn status_value(status: &str, name: &str) -> io::Result<u64> {
        status
            .lines()
            .find_map(|line| line.strip_prefix(name))
            .and_then(|value| value.split_whitespace().next())
            .and_then(|value| value.parse().ok())
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, format!("missing {name}")))
    }

    fn descendant_pids(server_pid: u32) -> io::Result<Vec<u32>> {
        let mut children = BTreeMap::<u32, Vec<u32>>::new();
        for entry in fs::read_dir("/proc")? {
            let entry = entry?;
            let Some(pid) = entry
                .file_name()
                .to_str()
                .and_then(|name| name.parse().ok())
            else {
                continue;
            };
            let Ok(stat) = fs::read_to_string(entry.path().join("stat")) else {
                continue;
            };
            let Some(parent_pid) = parent_pid(&stat) else {
                continue;
            };
            children.entry(parent_pid).or_default().push(pid);
        }
        let mut descendants = Vec::new();
        let mut pending = vec![server_pid];
        while let Some(parent) = pending.pop() {
            if let Some(direct) = children.get(&parent) {
                descendants.extend(direct);
                pending.extend(direct);
            }
        }
        descendants.sort_unstable();
        Ok(descendants)
    }

    fn parent_pid(stat: &str) -> Option<u32> {
        let after_name = stat.rsplit_once(") ")?.1;
        after_name.split_whitespace().nth(1)?.parse().ok()
    }
}

#[cfg(windows)]
pub(super) mod platform {
    use std::{collections::BTreeMap, io, mem};

    use windows_sys::Win32::{
        Foundation::{CloseHandle, HANDLE, INVALID_HANDLE_VALUE},
        System::Threading::{
            GetProcessHandleCount, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_VM_READ,
        },
    };

    use super::{ResourceSample, Sample};

    const TH32CS_SNAPPROCESS: u32 = 0x0000_0002;
    pub const MEMORY_KIND: &str = "working_set";
    pub const RESOURCE_KIND: &str = "handles";

    #[repr(C)]
    struct ProcessMemoryCounters {
        cb: u32,
        page_fault_count: u32,
        peak_working_set_size: usize,
        working_set_size: usize,
        quota_peak_paged_pool_usage: usize,
        quota_paged_pool_usage: usize,
        quota_peak_non_paged_pool_usage: usize,
        quota_non_paged_pool_usage: usize,
        pagefile_usage: usize,
        peak_pagefile_usage: usize,
    }

    #[repr(C)]
    struct ProcessEntry32W {
        size: u32,
        usage: u32,
        process_id: u32,
        default_heap_id: usize,
        module_id: u32,
        threads: u32,
        parent_process_id: u32,
        priority_class_base: i32,
        flags: u32,
        executable_file: [u16; 260],
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn K32GetProcessMemoryInfo(
            process: HANDLE,
            counters: *mut ProcessMemoryCounters,
            size: u32,
        ) -> i32;
        fn CreateToolhelp32Snapshot(flags: u32, process_id: u32) -> HANDLE;
        fn Process32FirstW(snapshot: HANDLE, entry: *mut ProcessEntry32W) -> i32;
        fn Process32NextW(snapshot: HANDLE, entry: *mut ProcessEntry32W) -> i32;
    }

    pub fn sample(server_pid: u32) -> io::Result<Sample> {
        #[expect(
            clippy::undocumented_unsafe_blocks,
            reason = "The PID comes from a live Child and the returned handle is checked and closed."
        )]
        let process = unsafe {
            OpenProcess(
                PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_VM_READ,
                0,
                server_pid,
            )
        };
        if process.is_null() {
            return Err(io::Error::last_os_error());
        }
        let result = (|| {
            let (memory_bytes, resource_count) = sample_process(process)?;
            let threads = process_entries()?
                .into_iter()
                .find_map(|(pid, _, threads)| (pid == server_pid).then_some(u64::from(threads)))
                .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "server process"))?;
            Ok(Sample {
                resources: ResourceSample {
                    memory_bytes,
                    virtual_memory_bytes: None,
                    resource_count,
                    threads,
                },
                descendants: descendant_pids(server_pid)?,
            })
        })();
        #[expect(
            clippy::undocumented_unsafe_blocks,
            reason = "process is a valid owned handle returned by OpenProcess."
        )]
        unsafe {
            CloseHandle(process)
        };
        result
    }

    fn sample_process(process: HANDLE) -> io::Result<(u64, u64)> {
        #[expect(
            clippy::undocumented_unsafe_blocks,
            reason = "The zeroed C structure is initialized with its size before the API call."
        )]
        let mut counters: ProcessMemoryCounters = unsafe { mem::zeroed() };
        counters.cb =
            u32::try_from(mem::size_of::<ProcessMemoryCounters>()).expect("counter structure size");
        #[expect(
            clippy::undocumented_unsafe_blocks,
            reason = "process is valid and counters points to writable memory of the declared size."
        )]
        let memory_ok = unsafe { K32GetProcessMemoryInfo(process, &raw mut counters, counters.cb) };
        if memory_ok == 0 {
            return Err(io::Error::last_os_error());
        }
        let mut handles = 0_u32;
        if {
            #[expect(
                clippy::undocumented_unsafe_blocks,
                reason = "process is valid and handles points to a writable u32."
            )]
            unsafe {
                GetProcessHandleCount(process, &raw mut handles)
            }
        } == 0
        {
            return Err(io::Error::last_os_error());
        }
        Ok((counters.working_set_size as u64, u64::from(handles)))
    }

    fn process_entries() -> io::Result<Vec<(u32, u32, u32)>> {
        #[expect(
            clippy::undocumented_unsafe_blocks,
            reason = "The API has no borrowed pointer arguments and the handle is checked and closed."
        )]
        let snapshot = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
        if snapshot == INVALID_HANDLE_VALUE {
            return Err(io::Error::last_os_error());
        }
        #[expect(
            clippy::undocumented_unsafe_blocks,
            reason = "The zeroed C structure receives its required size before enumeration."
        )]
        let mut entry: ProcessEntry32W = unsafe { mem::zeroed() };
        entry.size =
            u32::try_from(mem::size_of::<ProcessEntry32W>()).expect("process entry structure size");
        let mut entries = Vec::new();
        #[expect(
            clippy::undocumented_unsafe_blocks,
            reason = "snapshot and entry are valid for the duration of enumeration."
        )]
        let mut has_entry = unsafe { Process32FirstW(snapshot, &raw mut entry) } != 0;
        while has_entry {
            entries.push((entry.process_id, entry.parent_process_id, entry.threads));
            has_entry = {
                #[expect(
                    clippy::undocumented_unsafe_blocks,
                    reason = "snapshot and entry remain valid for the next enumeration call."
                )]
                unsafe {
                    Process32NextW(snapshot, &raw mut entry)
                }
            } != 0;
        }
        #[expect(
            clippy::undocumented_unsafe_blocks,
            reason = "snapshot is a valid owned handle."
        )]
        unsafe {
            CloseHandle(snapshot)
        };
        Ok(entries)
    }

    fn descendant_pids(server_pid: u32) -> io::Result<Vec<u32>> {
        let mut children = BTreeMap::<u32, Vec<u32>>::new();
        for (pid, parent_pid, _) in process_entries()? {
            children.entry(parent_pid).or_default().push(pid);
        }
        let mut descendants = Vec::new();
        let mut pending = vec![server_pid];
        while let Some(parent) = pending.pop() {
            if let Some(direct) = children.get(&parent) {
                descendants.extend(direct);
                pending.extend(direct);
            }
        }
        descendants.sort_unstable();
        Ok(descendants)
    }
}

pub(super) const THRESHOLD_POLICY: &str = "zero surviving controlled descendants is blocking; resource and thread tail growth require net growth >= 3, slope >= 0.25 per iteration, and increases in at least half of tail transitions; memory growth is observational";

pub(super) fn unix_ms_now() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system time")
        .as_millis()
}
