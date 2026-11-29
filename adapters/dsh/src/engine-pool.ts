import { realpathSync } from 'node:fs'
import { HarnessError } from '@deepseek-ai/dsh-llm'
import type { NativeEngine, NativeHostRuntime } from './native.ts'

export function canonicalOrUndefined(path: string): string | undefined {
  try {
    return realpathSync.native(path)
  } catch {
    return undefined
  }
}

interface EnginePoolEntry {
  readonly acquired: AcquiredEngine
  references: number
}

export interface AcquiredEngine {
  readonly engine: NativeEngine
  readonly root: string
}

export interface EngineCloseFailure {
  readonly root: string
  readonly phase: 'preflight' | 'release' | 'dispose'
  readonly error: unknown
}

export class EnginePool {
  private readonly entries = new Map<string, EnginePoolEntry>()
  private readonly pendingCloses = new Set<Promise<void>>()
  private disposed = false

  constructor(
    private readonly host: NativeHostRuntime,
    private readonly reportCloseFailure: (failure: EngineCloseFailure) => void,
  ) {}

  acquire(cwd: string): AcquiredEngine {
    if (this.disposed) {
      throw new HarnessError('dsh-agentshim: native engine pool is disposed', 'AGENTSHIM_ENGINE_CLOSED')
    }
    const canonical = canonicalOrUndefined(cwd)
    if (canonical === undefined) {
      throw new HarnessError(
        `dsh-agentshim: session cwd cannot be canonicalized: ${cwd}`,
        'AGENTSHIM_CWD_INVALID',
      )
    }
    let entry = this.entries.get(canonical)
    if (entry === undefined) {
      const engine = this.host.openEngine(canonical)
      const acquired = { engine, root: canonical }
      try {
        engine.verifyBash()
      } catch (error) {
        this.trackClose(acquired, 'preflight')
        throw error
      }
      entry = { acquired, references: 0 }
      this.entries.set(canonical, entry)
    }
    entry.references += 1
    return entry.acquired
  }

  release(root: string): void {
    const entry = this.entries.get(root)
    if (entry === undefined) return

    entry.references -= 1
    if (entry.references === 0) {
      this.entries.delete(root)
      this.trackClose(entry.acquired, 'release')
    }
  }

  async dispose(): Promise<void> {
    if (!this.disposed) {
      this.disposed = true
      const entries = [...this.entries.values()]
      this.entries.clear()
      for (const { acquired } of entries) this.trackClose(acquired, 'dispose')
    }
    await Promise.allSettled(this.pendingCloses)
  }

  private trackClose(entry: AcquiredEngine, phase: EngineCloseFailure['phase']): void {
    const tracked: Promise<void> = entry.engine.close()
      .catch((error: unknown) => {
        try {
          this.reportCloseFailure({ root: entry.root, phase, error })
        } catch {
        }
      })
      .finally(() => this.pendingCloses.delete(tracked))
    this.pendingCloses.add(tracked)
  }
}
