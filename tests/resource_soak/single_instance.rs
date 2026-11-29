use super::support::*;
use super::*;
use agentshim_core::tools::bash::detached::TERMINAL_RETENTION;

#[test]
#[ignore = "manual resource soak; run with --ignored --nocapture"]
#[allow(
    clippy::too_many_lines,
    reason = "the ignored fixture records one complete mixed soak scenario"
)]
fn mixed_workload_resource_soak() {
    let iterations = iteration_count();
    assert!(
        iterations >= 2,
        "resource soak requires at least two iterations"
    );
    let warm_up = warm_up_count(iterations);
    assert!(
        warm_up < iterations,
        "warm-up must be shorter than the soak"
    );

    let commit = command_output("git", &["rev-parse", "HEAD"]);
    let worktree = command_output("git", &["status", "--short"]);
    let production_worktree = command_output(
        "git",
        &["status", "--short", "--", "src", "Cargo.toml", "Cargo.lock"],
    );
    let toolchain = command_output("cargo", &["--version", "--verbose"]);
    let mut artifact = Artifact::create();
    artifact.write(&json!({
        "record_type": "metadata",
        "schema_version": 1,
        "scenario": "mixed_workload",
        "platform": env::consts::OS,
        "architecture": env::consts::ARCH,
        "commit": commit,
        "worktree_status": worktree,
        "production_server_unchanged": production_worktree.is_empty(),
        "production_worktree_status": production_worktree,
        "toolchain": toolchain,
        "runner_image": runner_image(),
        "iterations": iterations,
        "warm_up_iterations": warm_up,
        "measured_iterations": iterations - warm_up,
        "workload_iterations": iterations,
        "sample_unit": "one sequential read, glob, grep, and run_program cycle",
        "burst_epoch_policy": "one workload iteration per production burst epoch",
        "burst_quiet_ms": BURST_QUIET_MS,
        "started_unix_ms": unix_ms_now(),
    }));

    let mut session = Session::start();
    artifact.write(&json!({
        "record_type": "session",
        "server_pid": session.pid(),
    }));
    session.discover();
    let mut samples = Vec::with_capacity(iterations);
    let mut surviving_descendants = BTreeMap::<usize, Vec<u32>>::new();
    for iteration in 1..=iterations {
        let started = Instant::now();
        let outcomes = match run_mixed_cycle(&mut session) {
            Ok(outcomes) => outcomes,
            Err(failure) => {
                let sample = platform::sample(session.pid()).ok();
                let descendants = sample
                    .as_ref()
                    .map_or_else(Vec::new, |sample| sample.descendants.clone());
                let server_exit_status = session.close();
                artifact.write(&json!({
                    "record_type": "result",
                    "outcome": "fail",
                    "failure_kind": "tool",
                    "iteration": iteration,
                    "tool": failure.tool,
                    "request_id": failure.request_id,
                    "error_code": failure.code,
                    "error_details": failure.details,
                    "response": failure.response,
                    "active_descendant_pids": descendants,
                    "server_exit_status": server_exit_status,
                    "finished_unix_ms": unix_ms_now(),
                }));
                panic!(
                    "{} request {} failed during iteration {}",
                    failure.tool, failure.request_id, iteration
                );
            }
        };
        let sample = platform::sample(session.pid()).expect("sample server resources");
        if !sample.descendants.is_empty() {
            surviving_descendants.insert(iteration, sample.descendants.clone());
        }
        artifact.write(&json!({
            "record_type": "sample",
            "iteration": iteration,
            "phase": if iteration <= warm_up { "warm_up" } else { "measured" },
            "elapsed_ms": started.elapsed().as_millis(),
            "memory_kind": platform::MEMORY_KIND,
            "memory_bytes": sample.resources.memory_bytes,
            "virtual_memory_bytes": sample.resources.virtual_memory_bytes,
            "resource_kind": platform::RESOURCE_KIND,
            "resource_count": sample.resources.resource_count,
            "threads": sample.resources.threads,
            "active_descendant_pids": sample.descendants,
            "outcomes": outcomes,
        }));
        samples.push(sample.resources);
        wait_for_next_burst_epoch(iteration, iterations, std::slice::from_mut(&mut session));
    }

    let server_exit_status = session.close();
    let measured = &samples[warm_up..];
    let resource_growth = sustained_tail_growth(measured, |sample| sample.resource_count);
    let thread_growth = sustained_tail_growth(measured, |sample| sample.threads);
    let passed = server_exit_status.success
        && surviving_descendants.is_empty()
        && !resource_growth
        && !thread_growth;
    artifact.write(&json!({
        "record_type": "result",
        "outcome": if passed { "pass" } else { "fail" },
        "server_exit_status": server_exit_status,
        "surviving_descendants": surviving_descendants,
        "memory": metric_summary(measured, |sample| sample.memory_bytes),
        "resources": metric_summary(measured, |sample| sample.resource_count),
        "threads": metric_summary(measured, |sample| sample.threads),
        "resource_tail_growth_blocking": resource_growth,
        "thread_tail_growth_blocking": thread_growth,
        "threshold_policy": THRESHOLD_POLICY,
        "finished_unix_ms": unix_ms_now(),
    }));
    assert!(
        surviving_descendants.is_empty(),
        "controlled descendants survived: {surviving_descendants:?}"
    );
    assert!(!resource_growth, "resource count grew throughout the tail");
    assert!(!thread_growth, "thread count grew throughout the tail");
    assert!(
        server_exit_status.success,
        "server exited with {}",
        server_exit_status.status
    );
    println!("resource soak artifact: {}", artifact.path.display());
}

#[test]
#[ignore = "manual detached Bash resource soak; run with --ignored --nocapture"]
#[allow(
    clippy::too_many_lines,
    reason = "the ignored fixture records one complete detached bash soak scenario"
)]
fn detached_job_status_retention_and_termination_soak() {
    if agentshim::bash_report().is_err() {
        return;
    }
    let iterations = env::var("AGENTSHIM_BASH_JOB_SOAK_ITERATIONS")
        .ok()
        .map_or(200, |value| {
            value.parse::<usize>().expect("positive iteration count")
        });
    assert!(
        iterations >= 2 * TERMINAL_RETENTION,
        "soak must cross terminal retention twice"
    );
    fs::create_dir_all(Path::new(env!("CARGO_MANIFEST_DIR")).join("target/resource-soak"))
        .expect("soak log directory");
    let mut session = Session::start_bash_soak();
    session.discover();
    let idle = platform::sample(session.pid()).expect("idle resource sample");

    let mut active = Vec::new();
    for index in 0..16 {
        let response = session
            .call_tool_with_burst_backoff(
                "bash",
                json!({
                    "command": "sleep 300",
                    "detach": true,
                    "log_path": format!("target/resource-soak/active-{index}.log")
                }),
            )
            .expect("fill active roster");
        active.push(job_id(&response));
    }
    let full = session
        .call_tool_with_burst_backoff(
            "bash",
            json!({
                "command": "true",
                "detach": true,
                "log_path": "target/resource-soak/active-overflow.log"
            }),
        )
        .expect_err("seventeenth active job must be rejected");
    assert_eq!(full.code, "resource_busy");
    for job_id in active {
        let response = session
            .call_tool_with_burst_backoff(
                "bash",
                json!({ "action": "terminate", "job_id": job_id }),
            )
            .expect("terminate at detached capacity");
        assert!(response_text(&response).contains("State: terminated"));
    }
    assert!(
        platform::sample(session.pid())
            .expect("post-termination sample")
            .descendants
            .is_empty(),
        "controlled descendants survived the 16-owner termination"
    );
    poll_until_within(
        Duration::from_secs(10),
        "terminated trees to drain their handles",
        || {
            platform::sample(session.pid())
                .ok()
                .filter(|sample| sample.descendants.is_empty())
                .map(|_| ())
        },
    );

    let mut samples = Vec::with_capacity(iterations);
    let mut ids = VecDeque::with_capacity(iterations);
    for iteration in 0..iterations {
        poll_until_within(
            Duration::from_secs(5),
            "the previous churn tree to drain",
            || {
                platform::sample(session.pid())
                    .ok()
                    .filter(|sample| sample.descendants.is_empty())
                    .map(|_| ())
            },
        );
        let command = if iteration == 0 {
            "head -c 4194304 /dev/zero | tr '\\0' x"
        } else {
            "printf 'completed\\n'"
        };
        let response = session
            .call_tool_with_burst_backoff(
                "bash",
                json!({
                    "command": command,
                    "detach": true,
                    "log_path": "target/resource-soak/churn.log"
                }),
            )
            .expect("start churn job");
        let id = job_id(&response);
        poll_until_within(Duration::from_secs(10), "the churn job to complete", || {
            let status = session
                .call_tool_with_burst_backoff(
                    "bash_status",
                    json!({ "job_id": id, "tail_bytes": 16384 }),
                )
                .expect("status churn job");
            response_text(&status)
                .contains("State: completed")
                .then_some(())
        });
        for _ in 0..4 {
            let status = session
                .call_tool_with_burst_backoff(
                    "bash_status",
                    json!({ "job_id": id, "tail_bytes": 0 }),
                )
                .expect("repeated terminal status");
            assert!(response_text(&status).contains("State: completed"));
        }
        ids.push_back(id);
        samples.push(
            platform::sample(session.pid())
                .expect("resource sample")
                .resources,
        );
    }

    let first_retained = ids.len() - TERMINAL_RETENTION;
    let expired = session
        .call_tool_with_burst_backoff(
            "bash_status",
            json!({ "job_id": ids[first_retained - 1], "tail_bytes": 0 }),
        )
        .expect_err("the record just outside terminal retention must be evicted");
    assert_eq!(expired.code, "validation");
    session
        .call_tool_with_burst_backoff(
            "bash_status",
            json!({ "job_id": ids[first_retained], "tail_bytes": 0 }),
        )
        .expect("oldest record within terminal retention");

    let measured = &samples[samples.len() / 4..];
    let resource_growth = sustained_tail_growth(measured, |sample| sample.resource_count);
    let thread_growth = sustained_tail_growth(measured, |sample| sample.threads);
    let final_sample = platform::sample(session.pid()).expect("final resource sample");
    assert!(
        final_sample.descendants.is_empty(),
        "controlled descendants survived churn"
    );
    assert!(
        !resource_growth,
        "handle/fd count grew throughout the soak tail"
    );
    assert!(!thread_growth, "thread count grew throughout the soak tail");
    let final_resource_limit = idle.resources.resource_count
        + u64::try_from(TERMINAL_RETENTION).expect("terminal retention fits in u64")
        + 8;
    assert!(
        final_sample.resources.resource_count <= final_resource_limit,
        "OS resources exceed the idle baseline plus terminal log readers: limit={final_resource_limit}, final={}",
        final_sample.resources.resource_count
    );
    let exit = session.close();
    assert!(exit.success, "server exited with {}", exit.status);
}

fn job_id(response: &Value) -> String {
    response_text(response)
        .split_whitespace()
        .find_map(|part| part.strip_prefix("job_id="))
        .expect("detached response job_id")
        .to_owned()
}

fn response_text(response: &Value) -> &str {
    response["result"]["content"][0]["text"]
        .as_str()
        .expect("text response")
}
