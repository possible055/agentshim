use std::{
    path::Path,
    sync::{Arc, Mutex},
    time::Duration,
};

use crossbeam_channel::{Receiver, RecvTimeoutError, SendTimeoutError, Sender};
use grep_regex::RegexMatcher;
use grep_searcher::Searcher;
use ignore::types::Types;
use tokio::sync::OwnedSemaphorePermit;
use tokio_util::sync::CancellationToken;

use crate::{
    output::SkipReason,
    path::{FileAccess, ResolvedPath},
    runtime::{FileWorkCredit, FileWorkPool, MemoryReservation, RuntimeResources},
    tools::filter::CompiledGlobFilter,
    traversal::{
        OwnedTraversalEntry, ParallelTraversal, ParallelTraversalCallbacks, TraversalControl,
        TraversalEntry, TraversalSummary, prefer_parallel_root, walk, walk_parallel_batched,
    },
};

#[cfg(windows)]
use super::file_search::{
    OpenedCandidate, open_pinned_candidate, requires_path_identity, search_candidate_with_opened,
};
use super::{
    candidates::{Candidate, CandidateCollection, candidate},
    file_search::{
        FileOutcome, FileSearchContext, RetryReason, SearchPlan, build_searcher,
        search_file_with_searcher,
    },
    profile::{GrepProfiler, GrepStage, GrepWorkerActivity},
    request::{
        GrepBenchmarkVariant, GrepError, GrepMemoryPolicy, GrepMode, GrepRequest, GrepTraversal,
        PARALLEL_BATCH_SIZE,
    },
    result::{Page, ReduceControl},
};

type SearchResult = Result<FileOutcome, GrepError>;

const MAX_SEARCH_BATCH: usize = 8;
#[cfg(windows)]
const MAX_PINNED_PARENT_DEPTH: usize = 8;

fn search_batch_size(worker_count: usize, memory: GrepMemoryPolicy, mode: GrepMode) -> usize {
    if worker_count == 0 {
        return 1;
    }
    let permit = crate::runtime::MEMORY_PERMIT_BYTES;
    let available = (memory.request_bytes / permit)
        .saturating_sub(memory.base_reservation_bytes().div_ceil(permit));
    let per_worker = available / worker_count;
    (2..=MAX_SEARCH_BATCH)
        .rev()
        .find(|&size| memory.speculative_batch_bytes(mode, size).div_ceil(permit) <= per_worker)
        .unwrap_or(1)
}

enum SearchJob {
    Single(Candidate),
    Batch(Vec<Candidate>),
}

enum SearchResults {
    Single(SearchResult),
    Batch {
        results: Vec<SearchResult>,
        remaining: Vec<Candidate>,
    },
}

struct QueuedOutcome {
    results: Option<SearchResults>,
    _memory: OwnedSemaphorePermit,
    _credit: FileWorkCredit,
    profiler: GrepProfiler,
    bytes: usize,
}

impl QueuedOutcome {
    fn new(
        results: SearchResults,
        memory: OwnedSemaphorePermit,
        credit: FileWorkCredit,
        profiler: GrepProfiler,
        bytes: usize,
    ) -> Self {
        profiler.record_outcome_queued(bytes);
        Self {
            results: Some(results),
            _memory: memory,
            _credit: credit,
            profiler,
            bytes,
        }
    }
}

impl Drop for QueuedOutcome {
    fn drop(&mut self) {
        self.profiler.record_outcome_released(self.bytes);
    }
}

type SharedPipelineState = Arc<Mutex<PipelineState>>;

struct PipelineState {
    page: Page,
    pending: usize,
    batch: Vec<Candidate>,
    candidate_count: usize,
    stopped: bool,
    replay_in_order: bool,
    terminal_error: Option<GrepError>,
}

impl PipelineState {
    fn new(page: Page) -> Self {
        Self {
            page,
            pending: 0,
            batch: Vec::new(),
            candidate_count: 0,
            stopped: false,
            replay_in_order: false,
            terminal_error: None,
        }
    }

    fn request_ordered_replay(&mut self, context: &PipelineContext) {
        self.replay_in_order = true;
        self.stopped = true;
        context.retirement.cancel();
    }
}

#[derive(Clone)]
struct PipelineContext {
    cancellation: CancellationToken,
    retirement: CancellationToken,
    access: Arc<FileAccess>,
    matcher: Arc<RegexMatcher>,
    plan: SearchPlan,
    variant: GrepBenchmarkVariant,
    profiler: GrepProfiler,
    resources: RuntimeResources,
    memory: GrepMemoryPolicy,
    batch_size: usize,
}

#[allow(
    clippy::too_many_arguments,
    reason = "the pipeline keeps traversal, search, and resource controls explicit"
)]
pub fn pipelined_search(
    access: &Arc<FileAccess>,
    base: &ResolvedPath,
    matcher: Arc<RegexMatcher>,
    glob: Option<&CompiledGlobFilter>,
    types: Option<&Types>,
    include_ignored: bool,
    cancellation: &CancellationToken,
    traversal: GrepTraversal,
    literal_prefix: Option<&Path>,
    request: &GrepRequest,
    plan: SearchPlan,
    variant: GrepBenchmarkVariant,
    profiler: &GrepProfiler,
    resources: &RuntimeResources,
    request_memory: Option<MemoryReservation>,
) -> Result<Page, GrepError> {
    let single_file = access.metadata_kind(base)?.is_file;
    let pool = resources.file_work_pool();
    let lanes = pool.extra_capacity().saturating_add(1);
    let context = PipelineContext {
        cancellation: cancellation.clone(),
        retirement: CancellationToken::new(),
        access: Arc::clone(access),
        matcher,
        plan,
        variant,
        profiler: profiler.clone(),
        resources: resources.clone(),
        memory: plan.memory,
        batch_size: search_batch_size(pool.extra_capacity(), plan.memory, plan.mode),
    };
    let state = Arc::new(Mutex::new(PipelineState::new(Page::new(
        request,
        TraversalSummary::default(),
        plan.allow_early_stop,
        !single_file && pool.extra_capacity() > 0,
    ))));
    profiler.set_workload(0, lanes);

    let outcome_bytes = plan
        .memory
        .speculative_batch_bytes(plan.mode, context.batch_size)
        .max(1);
    let queue_capacity = outcome_queue_capacity(plan.memory.request_bytes, outcome_bytes, &pool);
    let (sender, receiver) = crossbeam_channel::bounded(queue_capacity);
    if single_file {
        search_single_file(base, glob, types, request, &context, &state);
    } else {
        let traversal_span = profiler.span(GrepStage::Pipeline);
        let summary = traverse(
            access,
            base,
            glob,
            types,
            include_ignored,
            cancellation,
            traversal,
            literal_prefix,
            request,
            &context,
            &state,
            &sender,
            &receiver,
            &pool,
        )?;
        let mut state_guard = state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        flush_batch(
            &mut state_guard,
            request,
            &context,
            &sender,
            &receiver,
            &pool,
        );
        drop(traversal_span);
        state_guard.page.set_traversal_summary(summary);
    }

    drain_pending(&state, &receiver, &context, request, single_file)?;
    let mut state = Arc::try_unwrap(state)
        .map_err(|_| GrepError::Worker("grep pipeline state was still shared".to_owned()))?
        .into_inner()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some(error) = state.terminal_error.take() {
        return Err(error);
    }
    if state.replay_in_order {
        drop(state);
        return replay_ordered(
            base,
            glob,
            types,
            include_ignored,
            literal_prefix,
            request,
            context,
            request_memory,
        );
    }
    if state.stopped {
        context.retirement.cancel();
    } else {
        state.page.mark_complete();
        profiler.set_scan_complete();
    }
    let reported_lanes = lanes.clamp(1, state.candidate_count.max(1));
    profiler.set_workload(state.candidate_count, reported_lanes);
    drop(request_memory);
    Ok(state.page)
}

#[allow(
    clippy::too_many_arguments,
    reason = "the ordered replay reuses the original traversal filters and resource lease"
)]
fn replay_ordered(
    base: &ResolvedPath,
    glob: Option<&CompiledGlobFilter>,
    types: Option<&Types>,
    include_ignored: bool,
    literal_prefix: Option<&Path>,
    request: &GrepRequest,
    mut context: PipelineContext,
    request_memory: Option<MemoryReservation>,
) -> Result<Page, GrepError> {
    let mut candidates = CandidateCollection::new(context.memory, request_memory);
    let mut admission = Ok(());
    let summary = walk(
        &context.access,
        base,
        include_ignored,
        &context.cancellation,
        literal_prefix,
        |entry| {
            if !matches_candidate_entry(glob, types, entry) {
                return TraversalControl::Continue;
            }
            admission = context
                .access
                .resolve_walked_entry(base, entry.key, entry.absolute)
                .map_err(GrepError::from)
                .and_then(candidate)
                .and_then(|candidate| candidates.admit(candidate));
            if admission.is_ok() {
                TraversalControl::Continue
            } else {
                TraversalControl::Stop
            }
        },
    )?;
    admission?;

    let mut state = PipelineState::new(Page::new(request, summary, false, false));
    context.retirement = CancellationToken::new();
    let candidates = candidates.in_display_order();
    context.profiler.set_workload(candidates.len(), 1);
    for candidate in candidates {
        if context.plan.mode == GrepMode::Content {
            (context.plan.skip, context.plan.probe) = state.page.exact_search_window();
        }
        let outcome = run_candidate(candidate, &context);
        reduce_candidate(
            &mut state,
            outcome,
            Some(candidate),
            request,
            false,
            &context,
        );
        if let Some(error) = state.terminal_error.take() {
            return Err(error);
        }
    }
    state.page.mark_complete();
    context.profiler.set_scan_complete();
    Ok(state.page)
}

fn search_single_file(
    base: &ResolvedPath,
    glob: Option<&CompiledGlobFilter>,
    types: Option<&Types>,
    request: &GrepRequest,
    context: &PipelineContext,
    state: &SharedPipelineState,
) {
    if let Some(types) = types
        && !types.matched(base.absolute(), false).is_whitelist()
    {
        return;
    }
    let file_name = base.absolute().file_name().unwrap_or_default();
    let match_path = Path::new(file_name);
    let matches = glob.is_none_or(|glob| glob.is_match(file_name, match_path, Some(base.key())));
    if !matches {
        return;
    }
    let candidate = match candidate(base.clone()) {
        Ok(candidate) => candidate,
        Err(error) => {
            let mut state_guard = state
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            record_error(&mut state_guard, context, error);
            return;
        }
    };
    let mut state_guard = state
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    state_guard.candidate_count = 1;
    let outcome = run_candidate(&candidate, context);
    reduce_candidate(
        &mut state_guard,
        outcome,
        Some(&candidate),
        request,
        true,
        context,
    );
}

#[allow(
    clippy::too_many_arguments,
    reason = "the traversal dependencies make pipeline and resource ownership explicit"
)]
fn traverse(
    access: &Arc<FileAccess>,
    base: &ResolvedPath,
    glob: Option<&CompiledGlobFilter>,
    types: Option<&Types>,
    include_ignored: bool,
    cancellation: &CancellationToken,
    requested: GrepTraversal,
    literal_prefix: Option<&Path>,
    request: &GrepRequest,
    context: &PipelineContext,
    state: &SharedPipelineState,
    sender: &Sender<QueuedOutcome>,
    receiver: &Receiver<QueuedOutcome>,
    pool: &Arc<FileWorkPool>,
) -> Result<TraversalSummary, GrepError> {
    let selected = resolve_traversal(access, base, requested, pool);
    let prefilter = |entry: TraversalEntry<'_>| matches_candidate_entry(glob, types, entry);
    let serial_visit = |entry: TraversalEntry<'_>| {
        let mut state = state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        visit_entry(
            access, base, glob, types, entry, request, context, &mut state, sender, receiver, pool,
        )
    };
    let parallel_visit = |batch: &[OwnedTraversalEntry]| {
        let mut state = state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        for entry in batch {
            if state.stopped {
                return TraversalControl::Stop;
            }
            let candidate = match candidate_from_owned_entry(access, base, entry) {
                Ok(candidate) => candidate,
                Err(error) => {
                    record_error(&mut state, context, error);
                    return TraversalControl::Stop;
                }
            };
            state.candidate_count = state.candidate_count.saturating_add(1);
            if !schedule_candidate(
                &mut state, candidate, request, context, sender, receiver, pool,
            ) {
                return TraversalControl::Stop;
            }
        }
        if state.stopped {
            TraversalControl::Stop
        } else {
            TraversalControl::Continue
        }
    };

    match selected {
        TraversalSelection::Serial => walk(
            access,
            base,
            include_ignored,
            cancellation,
            literal_prefix,
            serial_visit,
        )
        .map_err(GrepError::Traversal),
        TraversalSelection::Parallel { threads } => walk_parallel_batched(
            access,
            base,
            include_ignored,
            cancellation,
            ParallelTraversal {
                batch_size: PARALLEL_BATCH_SIZE,
                threads,
            },
            literal_prefix,
            &ParallelTraversalCallbacks {
                prefilter,
                visitor: parallel_visit,
            },
        )
        .map_err(GrepError::Traversal),
    }
}

#[derive(Clone, Copy)]
enum TraversalSelection {
    Serial,
    Parallel { threads: usize },
}

fn resolve_traversal(
    access: &FileAccess,
    base: &ResolvedPath,
    requested: GrepTraversal,
    pool: &FileWorkPool,
) -> TraversalSelection {
    let wants_parallel = match requested {
        GrepTraversal::Adaptive => prefer_parallel_root(access, base),
        #[cfg(any(test, feature = "bench-internals"))]
        GrepTraversal::ParallelBatched => true,
        #[cfg(any(test, feature = "bench-internals"))]
        GrepTraversal::Serial => false,
    };
    let threads = pool.extra_capacity().saturating_add(1).max(1);
    if wants_parallel && threads > 1 {
        TraversalSelection::Parallel { threads }
    } else {
        TraversalSelection::Serial
    }
}

#[allow(
    clippy::too_many_arguments,
    reason = "entry visitation needs the shared pipeline state and dispatch handles"
)]
fn visit_entry(
    access: &FileAccess,
    base: &ResolvedPath,
    glob: Option<&CompiledGlobFilter>,
    types: Option<&Types>,
    entry: TraversalEntry<'_>,
    request: &GrepRequest,
    context: &PipelineContext,
    state: &mut PipelineState,
    sender: &Sender<QueuedOutcome>,
    receiver: &Receiver<QueuedOutcome>,
    pool: &FileWorkPool,
) -> TraversalControl {
    if state.stopped {
        return TraversalControl::Stop;
    }
    if !matches_candidate_entry(glob, types, entry) {
        return TraversalControl::Continue;
    }
    let path = match access.resolve_walked_entry(base, entry.key, entry.absolute) {
        Ok(path) => path,
        Err(error) => {
            record_error(state, context, error.into());
            return TraversalControl::Stop;
        }
    };
    let candidate = match candidate(path) {
        Ok(candidate) => candidate,
        Err(error) => {
            record_error(state, context, error);
            return TraversalControl::Stop;
        }
    };
    state.candidate_count = state.candidate_count.saturating_add(1);
    if schedule_candidate(state, candidate, request, context, sender, receiver, pool) {
        TraversalControl::Continue
    } else {
        TraversalControl::Stop
    }
}

fn candidate_from_owned_entry(
    access: &FileAccess,
    base: &ResolvedPath,
    entry: &OwnedTraversalEntry,
) -> Result<Candidate, GrepError> {
    candidate(access.resolve_walked_entry(base, &entry.key, &entry.absolute)?)
}

fn matches_candidate_entry(
    glob: Option<&CompiledGlobFilter>,
    types: Option<&Types>,
    entry: TraversalEntry<'_>,
) -> bool {
    let is_candidate = entry
        .file_type
        .is_some_and(|file_type| file_type.is_file() || file_type.is_symlink());
    if !is_candidate {
        return false;
    }
    if let Some(types) = types
        && !types.matched(entry.match_path, false).is_whitelist()
    {
        return false;
    }
    glob.is_none_or(|glob| glob.is_match(entry.file_name, entry.match_path, Some(entry.key)))
}

fn schedule_candidate(
    state: &mut PipelineState,
    candidate: Candidate,
    request: &GrepRequest,
    context: &PipelineContext,
    sender: &Sender<QueuedOutcome>,
    receiver: &Receiver<QueuedOutcome>,
    pool: &FileWorkPool,
) -> bool {
    if context.batch_size == 1 {
        return schedule_batch(
            state,
            std::slice::from_ref(&candidate),
            request,
            context,
            sender,
            receiver,
            pool,
        );
    }
    #[cfg(windows)]
    if state
        .batch
        .first()
        .is_some_and(|first| !first.path.has_same_parent(&candidate.path))
        && !flush_batch(state, request, context, sender, receiver, pool)
    {
        return false;
    }
    state.batch.push(candidate);
    if state.batch.len() < context.batch_size {
        return !state.stopped;
    }
    flush_batch(state, request, context, sender, receiver, pool)
}

fn flush_batch(
    state: &mut PipelineState,
    request: &GrepRequest,
    context: &PipelineContext,
    sender: &Sender<QueuedOutcome>,
    receiver: &Receiver<QueuedOutcome>,
    pool: &FileWorkPool,
) -> bool {
    if state.stopped || state.batch.is_empty() {
        return !state.stopped;
    }
    let mut candidates = std::mem::take(&mut state.batch);
    let keep_going = schedule_batch(state, &candidates, request, context, sender, receiver, pool);
    candidates.clear();
    state.batch = candidates;
    keep_going
}

fn schedule_batch(
    state: &mut PipelineState,
    candidates: &[Candidate],
    request: &GrepRequest,
    context: &PipelineContext,
    sender: &Sender<QueuedOutcome>,
    receiver: &Receiver<QueuedOutcome>,
    pool: &FileWorkPool,
) -> bool {
    loop {
        if state.stopped {
            return false;
        }
        if try_dispatch(candidates, context, sender, pool) {
            state.pending = state.pending.saturating_add(1);
            return true;
        }
        if state.pending == 0 {
            scan_inline(state, candidates, request, context);
            return !state.stopped;
        }
        if let Err(error) = receive_one(state, receiver, request, context) {
            record_error(state, context, error);
            return false;
        }
    }
}

fn try_dispatch(
    candidates: &[Candidate],
    context: &PipelineContext,
    sender: &Sender<QueuedOutcome>,
    pool: &FileWorkPool,
) -> bool {
    #[cfg(windows)]
    if context.resources.workers_saturated() {
        return false;
    }
    let Some(credit) = pool.try_credit() else {
        return false;
    };
    let Some(open_file) = context.resources.try_acquire_open_file() else {
        drop(credit);
        return false;
    };
    let charge = context
        .memory
        .speculative_batch_bytes(context.plan.mode, candidates.len());
    let Some(memory) = context.resources.try_reserve_memory(charge) else {
        drop((credit, open_file));
        return false;
    };
    context.profiler.record_speculative_lease(charge, true);
    let search = match candidates {
        [candidate] => SearchJob::Single(candidate.clone()),
        _ => SearchJob::Batch(candidates.to_vec()),
    };
    let context = context.clone();
    let sender = sender.clone();
    let job = move |credit| {
        let _worker_activity = GrepWorkerActivity::enter();
        let results = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| match search {
            SearchJob::Single(candidate) => {
                SearchResults::Single(run_candidate(&candidate, &context))
            }
            SearchJob::Batch(candidates) => run_batch(candidates, &context),
        }))
        .unwrap_or_else(|_| {
            SearchResults::Single(Err(GrepError::Worker("grep worker panicked".to_owned())))
        });
        drop(open_file);
        let mut outcome =
            QueuedOutcome::new(results, memory, credit, context.profiler.clone(), charge);
        loop {
            match sender.send_timeout(outcome, Duration::from_millis(10)) {
                Ok(()) | Err(SendTimeoutError::Disconnected(_)) => break,
                Err(SendTimeoutError::Timeout(returned)) => {
                    outcome = returned;
                    if context.cancellation.is_cancelled() {
                        break;
                    }
                }
            }
        }
    };
    if pool.spawn(credit, job).is_err() {
        return false;
    }
    true
}

fn receive_one(
    state: &mut PipelineState,
    receiver: &Receiver<QueuedOutcome>,
    request: &GrepRequest,
    context: &PipelineContext,
) -> Result<(), GrepError> {
    loop {
        match receiver.recv_timeout(Duration::from_millis(10)) {
            Ok(outcome) => {
                state.pending = state.pending.saturating_sub(1);
                if !state.stopped {
                    reduce_batch(state, outcome, request, false, context);
                }
                return Ok(());
            }
            Err(RecvTimeoutError::Timeout) => {
                if context.cancellation.is_cancelled() {
                    return Err(GrepError::Cancelled);
                }
            }
            Err(RecvTimeoutError::Disconnected) => {
                return Err(GrepError::Worker("grep worker pool stopped".to_owned()));
            }
        }
    }
}

fn drain_pending(
    state: &SharedPipelineState,
    receiver: &Receiver<QueuedOutcome>,
    context: &PipelineContext,
    request: &GrepRequest,
    single_file: bool,
) -> Result<(), GrepError> {
    loop {
        let pending = state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .pending;
        if pending == 0 {
            return Ok(());
        }
        let outcome = loop {
            match receiver.recv_timeout(Duration::from_millis(10)) {
                Ok(outcome) => break outcome,
                Err(RecvTimeoutError::Timeout) if context.cancellation.is_cancelled() => {
                    return Err(GrepError::Cancelled);
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => {
                    return Err(GrepError::Worker("grep worker pool stopped".to_owned()));
                }
            }
        };
        let mut state = state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        state.pending = state.pending.saturating_sub(1);
        if !state.stopped {
            reduce_batch(&mut state, outcome, request, single_file, context);
        }
    }
}

fn reduce_batch(
    state: &mut PipelineState,
    mut outcome: QueuedOutcome,
    request: &GrepRequest,
    single_file: bool,
    context: &PipelineContext,
) {
    let (mut results, remaining) = match outcome
        .results
        .take()
        .expect("queued outcome consumed once")
    {
        SearchResults::Single(result) => {
            drop(outcome);
            reduce_candidate(state, result, None, request, single_file, context);
            return;
        }
        SearchResults::Batch { results, remaining } => (results, remaining),
    };
    let Some(last) = results.pop() else {
        return;
    };
    for result in results {
        reduce_candidate(state, result, None, request, single_file, context);
        if state.stopped {
            return;
        }
    }

    drop(outcome);
    reduce_candidate(state, last, None, request, single_file, context);
    if !state.stopped {
        scan_inline(state, &remaining, request, context);
    }
}

fn needs_retry(outcome: &SearchResult) -> bool {
    outcome
        .as_ref()
        .is_ok_and(|outcome| outcome.retry.is_some())
}

fn scan_inline(
    state: &mut PipelineState,
    candidates: &[Candidate],
    request: &GrepRequest,
    context: &PipelineContext,
) {
    for (candidate, outcome) in search_batch(candidates, context) {
        reduce_candidate(state, outcome, Some(candidate), request, false, context);
        if state.stopped {
            break;
        }
    }
}

fn reduce_candidate(
    state: &mut PipelineState,
    outcome: SearchResult,
    candidate: Option<&Candidate>,
    request: &GrepRequest,
    single_file: bool,
    context: &PipelineContext,
) {
    let mut outcome = match outcome {
        Ok(outcome) => outcome,
        Err(error) => {
            record_error(state, context, error);
            return;
        }
    };
    if outcome.retired {
        return;
    }
    if let Some(reason) = outcome.retry {
        if reason == RetryReason::Capture && state.page.uses_top_k() {
            state.request_ordered_replay(context);
            return;
        }
        let Some(candidate) = candidate.cloned().or_else(|| {
            outcome.path.as_ref().map(|path| Candidate {
                path: Arc::clone(path),
            })
        }) else {
            record_error(
                state,
                context,
                GrepError::Worker("retry outcome has no candidate path".to_owned()),
            );
            return;
        };
        match run_isolated_retry(&candidate, context, &state.page, reason) {
            Ok(retried) => outcome = retried,
            Err(GrepError::MemoryBusy) if state.pending != 0 => {
                state.request_ordered_replay(context);
                return;
            }
            Err(GrepError::MemoryBusy) => {}
            Err(error) => {
                record_error(state, context, error);
                return;
            }
        }
        if let Some(reason) = outcome.retry {
            match reason {
                RetryReason::Capture if state.page.uses_top_k() => {
                    state.request_ordered_replay(context);
                    return;
                }
                RetryReason::Capture => {
                    outcome = FileOutcome::skipped(outcome.path, SkipReason::CaptureBudget);
                }
                RetryReason::HeapLimit => {
                    outcome = FileOutcome::skipped(outcome.path, SkipReason::LineExceedsSearchHeap);
                }
            }
        }
    }
    context.profiler.record_reduced_candidate();
    match state
        .page
        .reduce(outcome, request.mode.unwrap_or_default(), single_file)
    {
        Ok(ReduceControl::Continue) => {
            if state.page.uses_top_k() && !state.page.retaining {
                state.request_ordered_replay(context);
            }
        }
        Ok(ReduceControl::PageFull) => {
            state.stopped = true;
            context.retirement.cancel();
        }
        Err(error) => record_error(state, context, error),
    }
}

fn search_batch<'a>(
    candidates: &'a [Candidate],
    context: &'a PipelineContext,
) -> impl Iterator<Item = (&'a Candidate, SearchResult)> {
    let mut searcher = None;
    #[cfg(windows)]
    let mut preopened = preopen_same_parent(candidates, context);
    candidates.iter().map(move |candidate| {
        let current =
            searcher.get_or_insert_with(|| build_searcher(context.plan, context.variant.source));
        #[cfg(not(windows))]
        let result = run_with_searcher(candidate, context, current);
        #[cfg(windows)]
        let result = match preopened.as_mut().and_then(|(files, _)| files.next()) {
            Some(opened) => search_candidate_with_opened(
                candidate,
                &file_context(context),
                current,
                opened,
                || {},
            ),
            None => run_with_searcher(candidate, context, current),
        };
        if needs_retry(&result) {
            searcher = None;
            #[cfg(windows)]
            {
                preopened = None;
            }
        }
        (candidate, result)
    })
}

fn run_batch(mut candidates: Vec<Candidate>, context: &PipelineContext) -> SearchResults {
    let mut results = Vec::with_capacity(candidates.len());
    for (_, result) in search_batch(&candidates, context) {
        let stop = result
            .as_ref()
            .map_or(true, |outcome| outcome.retired || outcome.retry.is_some());
        results.push(result);
        if stop {
            break;
        }
    }
    let remaining = if results.last().is_some_and(needs_retry) {
        candidates.split_off(results.len())
    } else {
        Vec::new()
    };
    SearchResults::Batch { results, remaining }
}

#[cfg(windows)]
fn preopen_same_parent(
    candidates: &[Candidate],
    context: &PipelineContext,
) -> Option<(
    std::vec::IntoIter<std::io::Result<OpenedCandidate>>,
    OwnedSemaphorePermit,
)> {
    if candidates.len() < 2 || requires_path_identity(context.variant.pathname_reopen) {
        return None;
    }
    let first = &candidates.first()?.path;
    if first.is_external() {
        return None;
    }
    let depth = first.capability_key().parent()?.components().count();
    if !(1..=MAX_PINNED_PARENT_DEPTH).contains(&depth) {
        return None;
    }
    let _directory_permits = context
        .resources
        .try_acquire_open_files(u32::try_from(depth).ok()?)?;
    let file_permits = context
        .resources
        .try_acquire_open_files(u32::try_from(candidates.len() - 1).ok()?)?;
    let parent = match context.access.pin_repository_parent(first) {
        Ok(parent) => parent?,
        Err(error) => {
            tracing::debug!(target: "agentshim", event = "grep_parent_pin_unavailable", %error);
            return None;
        }
    };
    let mut files = Vec::with_capacity(candidates.len());
    for candidate in candidates {
        if context.cancellation.is_cancelled() {
            return None;
        }
        files.push(open_pinned_candidate(
            &context.access,
            &candidate.path,
            &context.profiler,
            || parent.open_leaf(&candidate.path),
        ));
    }
    Some((files.into_iter(), file_permits))
}

fn run_candidate(candidate: &Candidate, context: &PipelineContext) -> SearchResult {
    if context.cancellation.is_cancelled() {
        return Err(GrepError::Cancelled);
    }
    let mut searcher = build_searcher(context.plan, context.variant.source);
    run_with_searcher(candidate, context, &mut searcher)
}

fn run_with_searcher(
    candidate: &Candidate,
    context: &PipelineContext,
    searcher: &mut Searcher,
) -> SearchResult {
    search_file_with_searcher(candidate, &file_context(context), searcher, || {})
}

fn file_context(context: &PipelineContext) -> FileSearchContext<'_> {
    FileSearchContext {
        access: &context.access,
        matcher: &context.matcher,
        plan: context.plan,
        cancellation: &context.cancellation,
        retirement: &context.retirement,
        variant: context.variant,
        profiler: &context.profiler,
        resources: Some(&context.resources),
    }
}

fn run_isolated_retry(
    candidate: &Candidate,
    context: &PipelineContext,
    page: &Page,
    reason: RetryReason,
) -> SearchResult {
    let mut retry_context = context.clone();
    retry_context.retirement = CancellationToken::new();
    if retry_context.plan.mode == GrepMode::Content && !page.uses_top_k() {
        let (skip, probe) = page.exact_search_window();
        retry_context.plan.skip = skip;
        retry_context.plan.probe = probe;
    }
    if reason == RetryReason::Capture {
        let outcome = run_candidate(candidate, &retry_context)?;
        retry_context.profiler.record_retry(
            true,
            retry_context.memory.capture_bytes,
            outcome.retry.is_none() && outcome.skip.is_none(),
        );
        return Ok(outcome);
    }

    let ceiling = context.memory.large_search_heap_ceiling();
    let base = context.memory.base_search_heap_bytes;
    let mut heap = base;
    while heap < ceiling {
        heap = heap.saturating_mul(2).max(1).min(ceiling);
        let Some(memory) = context.resources.try_reserve_memory(heap - base) else {
            context.profiler.record_retry(false, heap, false);
            return Err(GrepError::MemoryBusy);
        };
        retry_context.plan.memory.base_search_heap_bytes = heap;
        let outcome = run_candidate(candidate, &retry_context)?;
        drop(memory);
        context.profiler.record_retry(
            false,
            heap,
            outcome.retry.is_none() && outcome.skip.is_none(),
        );
        if outcome.retry != Some(RetryReason::HeapLimit) {
            return Ok(outcome);
        }
    }
    Ok(FileOutcome::retry(
        Some(Arc::clone(&candidate.path)),
        RetryReason::HeapLimit,
    ))
}

fn record_error(state: &mut PipelineState, context: &PipelineContext, error: GrepError) {
    if state.terminal_error.is_none() {
        state.terminal_error = Some(error);
    }
    state.stopped = true;
    context.retirement.cancel();
}

fn outcome_queue_capacity(
    request_bytes: usize,
    outcome_bytes: usize,
    pool: &FileWorkPool,
) -> usize {
    let byte_capacity = request_bytes.div_ceil(outcome_bytes.max(1)).max(1);
    pool.extra_capacity().max(1).min(byte_capacity)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn outcome_queue_is_bounded_by_workers_and_bytes() {
        let pool = FileWorkPool::new(16);
        assert_eq!(outcome_queue_capacity(8 * 1024, 4 * 1024, &pool), 2);
        assert_eq!(outcome_queue_capacity(8 * 1024, 16 * 1024, &pool), 1);
        assert_eq!(outcome_queue_capacity(usize::MAX, 1, &pool), 15);
    }
}
