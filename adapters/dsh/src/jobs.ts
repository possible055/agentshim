import type { Context } from '@deepseek-ai/cordis'
import { HarnessError } from '@deepseek-ai/dsh-llm'
import type { JobHooks, JobId, JobOutcome } from '@deepseek-ai/dsh-jobs'
import { TOOL_ABORTED } from '@deepseek-ai/dsh-tools'
import type { ToolRunContext } from '@deepseek-ai/dsh-tools'
import type { ProcessPolicy } from './policy.ts'
import { nativeAttribution, nativeBashArgs } from './native.ts'
import type { NativeArtifactPublished, NativeEngine, NativeJobHandle, NativeJobOutcome } from './native.ts'

const JOB_OUTPUT_LIMIT_BYTES = 64 * 1024

export interface BackgroundSandboxObservation {
  readonly mode: string
  readonly enforcement?: 'full' | 'partial'
}

export interface BackgroundOutcomeSnapshot {
  readonly outcome?: NativeJobOutcome
  readonly sandbox?: BackgroundSandboxObservation
  readonly error?: string
}

interface BackgroundOutcomeRecord {
  readonly sandbox?: BackgroundSandboxObservation
  outcome?: NativeJobOutcome
  error?: string
}

const MAX_OUTCOME_RECORDS = 256

export class BackgroundJobManager {
  private readonly active = new Set<JobHooks>()
  private readonly outcomes = new Map<string, BackgroundOutcomeRecord>()

  track(handle: NativeJobHandle, done: Promise<JobOutcome>): JobHooks {
    let active: NativeJobHandle | undefined = handle
    const hooks: JobHooks = {
      cancel(reason) {
        active?.cancel(reason ?? 'dsh job cancelled')
        active = undefined
      },
      done: done.finally(() => {
        active = undefined
        this.active.delete(hooks)
      }),
    }
    this.active.add(hooks)
    return hooks
  }

  rememberOutcome(
    jobId: string,
    promise: Promise<NativeJobOutcome>,
    sandbox: BackgroundSandboxObservation | undefined,
  ): void {
    const record: BackgroundOutcomeRecord = sandbox === undefined ? {} : { sandbox }
    this.outcomes.set(jobId, record)
    while (this.outcomes.size > MAX_OUTCOME_RECORDS) {
      const oldest = this.outcomes.keys().next().value
      if (oldest === undefined) break
      this.outcomes.delete(oldest)
    }
    void promise.then(
      outcome => { record.outcome = outcome },
      error => { record.error = error instanceof Error ? error.message : String(error) },
    )
  }

  outcome(jobId: string): BackgroundOutcomeSnapshot | undefined {
    const record = this.outcomes.get(jobId)
    if (record === undefined) return undefined
    return record
  }

  async dispose(): Promise<void> {
    const active = [...this.active]
    for (const hooks of active) hooks.cancel('dsh-agentshim plugin unloaded')
    await Promise.allSettled(active.map(hooks => hooks.done))
    this.outcomes.clear()
  }
}

function abortedError(): HarnessError {
  const error = new HarnessError('tool call aborted', TOOL_ABORTED)
  error.name = 'AbortError'
  return error
}

export interface BackgroundBashInput {
  readonly command: string
  readonly wire: Record<string, unknown>
  readonly onArtifacts: (artifacts: readonly NativeArtifactPublished[]) => void
}

export async function startBackgroundBashNative(
  ctx: Context,
  engine: NativeEngine,
  policy: ProcessPolicy,
  manager: BackgroundJobManager,
  input: BackgroundBashInput,
  exec: ToolRunContext,
): Promise<JobId> {
  const jobs = ctx.get('jobs')
  if (jobs === undefined) {
    throw new HarnessError('background jobs unavailable: load @deepseek-ai/dsh-jobs and @deepseek-ai/dsh-tool-jobs', 'AGENTSHIM_BACKGROUND_UNAVAILABLE')
  }
  if (exec.signal.aborted) throw abortedError()
  const prepared = engine.prepareBash(nativeBashArgs(ctx, exec, input.wire, true), exec.signal)
  try {
    const decision = await policy.wrapArgv('bash', prepared.argv, input.wire, exec)
    if (decision.mode !== 'danger-full-access' && decision.wrappedArgv === undefined) {
      throw new HarnessError('sandbox confinement returned no wrapped argv', 'SANDBOX_UNAVAILABLE')
    }
    if (exec.signal.aborted) throw abortedError()
    const wrappedArgv = decision.wrappedArgv === undefined ? undefined : [...decision.wrappedArgv]
    let source: NativeJobHandle
    let outputFailure: string | undefined

    return jobs.start({
      kind: 'bash',
      label: input.command,
      toolCall: { callId: exec.callId, rootCallId: exec.rootCallId },
      outputLimitBytes: JOB_OUTPUT_LIMIT_BYTES,
      ...(exec.agent === undefined ? {} : { owner: exec.agent.id }),
      output: [{
        read(fromByte) {
          try {
            return source.readOutput(fromByte)
          } catch (error) {
            outputFailure = `background output collection failed: ${error instanceof Error ? error.message : String(error)}`
            source.cancel(outputFailure)
            throw error
          }
        },
      }],
      run(job) {
        const handle = engine.startBackgroundPrepared(prepared.handle, wrappedArgv, nativeAttribution(decision.attribution))
        source = handle
        const outcomePromise = handle.done().then(outcome => {
          input.onArtifacts(outcome.artifacts)
          return outcome
        }).finally(() => handle.dispose())
        manager.rememberOutcome(job.id, outcomePromise, decision.attribution)

        const done = outcomePromise.then((outcome): JobOutcome => {
          if (outputFailure !== undefined) return { status: 'failed', detail: outputFailure }
          if (outcome.status === 'timed_out') return { status: 'failed', detail: `timed_out: ${outcome.detail}` }
          const exitCode = outcome.exitCode
          return {
            status: outcome.status,
            detail: outcome.detail,
            ...(exitCode !== undefined && /^\d+$/.test(exitCode) ? { exitCode: Number(exitCode) } : {}),
          }
        }, (error: unknown): JobOutcome => ({
          status: 'failed',
          detail: error instanceof Error ? error.message : String(error),
        }))
        return manager.track(handle, done)
      },
    })
  } catch (error) {
    engine.discardPrepared(prepared.handle)
    throw error
  }
}
