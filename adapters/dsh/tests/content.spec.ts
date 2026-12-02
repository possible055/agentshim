import { describe, expect, it, vi } from 'vitest'
import { mkdtemp, rm } from 'node:fs/promises'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { Context } from '@deepseek-ai/cordis'
import LocalAttachmentStore from '@deepseek-ai/dsh-attachment-local'
import type { ToolRunContext } from '@deepseek-ai/dsh-tools'
import { materializeContent } from '../src/content.ts'

const signal = new AbortController().signal
const PNG_1X1 = 'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg=='

function stubContext(services: Record<string, unknown>): Context {
  return { get: (name: string) => services[name] } as unknown as Context
}

function stubExec(overrides: Record<string, unknown> = {}): ToolRunContext {
  return {
    signal,
    callId: 'c1',
    name: 'read',
    arguments: {},
    deferContext: vi.fn(),
    ...overrides,
  } as unknown as ToolRunContext
}

function routedAgent() {
  return {
    session: { requestHeader: () => undefined },
    options: { provider: 'p', model: 'm' },
  }
}

function stubLlm(modalities: readonly string[]) {
  return { resolveModelInfo: vi.fn(async () => ({ inputModalities: modalities })) }
}

describe('materializeContent', () => {
  it('passes text-only content through without needing any service', async () => {
    const blocks = await materializeContent(stubContext({}), stubExec(), [{ type: 'text', text: 'plain' }])
    expect(blocks).toEqual([{ type: 'text', text: 'plain' }])
  })

  it('refuses images without an attachment store, pointing at the text-mode retry', async () => {
    const error = await materializeContent(stubContext({}), stubExec(), [
      { type: 'text', text: 'page 1' },
      { type: 'image', data: PNG_1X1, mimeType: 'image/png' },
    ]).then(() => { throw new Error('expected rejection') }, reason => reason)
    expect(error).toMatchObject({ code: 'AGENTSHIM_IMAGE_STORAGE_UNAVAILABLE' })
    expect(String(error.message)).toContain('pdf_mode: "text"')
  })

  it('refuses images when the model route cannot be resolved', async () => {
    const error = await materializeContent(stubContext({ attachments: {} }), stubExec(), [
      { type: 'image', data: PNG_1X1, mimeType: 'image/png' },
    ]).then(() => { throw new Error('expected rejection') }, reason => reason)
    expect(error).toMatchObject({ code: 'AGENTSHIM_IMAGE_ROUTE_UNRESOLVED' })
  })

  it('refuses images on a text-only model route', async () => {
    const exec = stubExec({ agent: routedAgent() })
    const error = await materializeContent(stubContext({ attachments: {}, llm: stubLlm(['text']) }), exec, [
      { type: 'image', data: PNG_1X1, mimeType: 'image/png' },
    ]).then(() => { throw new Error('expected rejection') }, reason => reason)
    expect(error).toMatchObject({ code: 'AGENTSHIM_IMAGE_ROUTE_UNSUPPORTED' })
  })

  it('persists images via batch saveImages', async () => {
    const saveImages = vi.fn(async () => [
      { attachmentId: 'att-1', mediaType: 'image/png', bytes: 70, width: 1, height: 1 },
      { attachmentId: 'att-2', mediaType: 'image/png', bytes: 70, width: 1, height: 1 },
    ])
    const attachments = { saveImages }
    const deferContext = vi.fn()
    const exec = stubExec({ agent: routedAgent(), parent: Symbol('code-mode') as never, deferContext })
    const blocks = await materializeContent(stubContext({ attachments, llm: stubLlm(['text', 'image']) }), exec, [
      { type: 'text', text: 'header' },
      { type: 'image', data: PNG_1X1, mimeType: 'image/png' },
      { type: 'image', data: PNG_1X1, mimeType: 'image/png' },
    ])
    expect(blocks).toHaveLength(3)
    expect(blocks[1]).toMatchObject({ type: 'image', attachment: { attachmentId: 'att-1' } })
    expect(blocks[2]).toMatchObject({ type: 'image', attachment: { attachmentId: 'att-2' } })
    expect(saveImages).toHaveBeenCalledTimes(1)
    expect(deferContext).not.toHaveBeenCalled()
  })

  it('preserves originalDimensions on normalized images from the attachment store', async () => {
    const saveImages = vi.fn(async () => [
      {
        attachmentId: 'att-norm',
        mediaType: 'image/png',
        bytes: 70,
        width: 500,
        height: 500,
        originalDimensions: { width: 4000, height: 4000 },
      },
    ])
    const attachments = { saveImages }
    const exec = stubExec({ agent: routedAgent() })
    const blocks = await materializeContent(stubContext({ attachments, llm: stubLlm(['image']) }), exec, [
      { type: 'image', data: PNG_1X1, mimeType: 'image/png' },
    ])
    expect(blocks).toHaveLength(1)
    expect(blocks[0]).toMatchObject({
      type: 'image',
      attachment: {
        attachmentId: 'att-norm',
        originalDimensions: { width: 4000, height: 4000 },
      },
    })
  })

  it('maps DSH attachment admission failures to AgentShim errors', async () => {
    const root = await mkdtemp(join(tmpdir(), 'agentshim-image-admission-'))
    const ctx = new Context()
    const store = ctx.plugin(LocalAttachmentStore, {
      dshHome: root, maxImagesPerMessage: 2, maxImageBytes: 80, maxMessageImageBytes: 130,
    })
    const exec = stubExec({ agent: routedAgent() })
    const png = { type: 'image', data: PNG_1X1, mimeType: 'image/png' } as const
    try {
      await store
      const services = stubContext({ attachments: ctx.attachments, llm: stubLlm(['image']) })
      for (const data of ['not*base64!', 'AB==']) {
        await expect(materializeContent(services, exec, [{ ...png, data }]))
          .rejects.toMatchObject({ code: 'AGENTSHIM_INVALID_IMAGE_DATA' })
      }
      for (const images of [
        [{ ...png, mimeType: 'image/bmp' }],
        [{ ...png, data: 'AAAA'.repeat(28) }],
        [png, png],
        [png, png, png],
      ]) {
        await expect(materializeContent(services, exec, images)).rejects.toMatchObject({
          code: 'AGENTSHIM_IMAGE_LIMIT_EXCEEDED',
          message: expect.stringContaining('pdf_mode: "text"'),
        })
      }
    } finally {
      await store.dispose()
      await rm(root, { recursive: true, force: true })
    }
  })
})
