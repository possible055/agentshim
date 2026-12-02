import type { Context } from '@deepseek-ai/cordis'
import { admitEncodedImages, isImageAdmissionError } from '@deepseek-ai/dsh-attachment'
import type { EncodedImageAttachment, ImageAttachmentRef } from '@deepseek-ai/dsh-attachment'
import { HarnessError } from '@deepseek-ai/dsh-llm'
import type { ContentBlock } from '@deepseek-ai/dsh-llm'
import type { ToolRunContext } from '@deepseek-ai/dsh-tools'

export interface RawImageBlock {
  readonly type: 'image'
  readonly data: string
  readonly mimeType: string
}

export type RawContentBlock =
  | { readonly type: 'text'; readonly text: string }
  | RawImageBlock

const PDF_TEXT_RETRY_HINT = ' — retry the same call with pdf_mode: "text" to receive page Markdown instead'

async function assertImageCapableRoute(ctx: Context, exec: ToolRunContext): Promise<void> {
  const routed = exec.agent?.session.requestHeader()?.config
  const provider = routed?.provider ?? exec.agent?.options.provider
  const model = routed?.model ?? exec.agent?.options.model
  const llm = ctx.get('llm')
  if (provider === undefined || model === undefined || llm === undefined) {
    throw new HarnessError(`cannot deliver an image from agentshim: the current model route could not be resolved${PDF_TEXT_RETRY_HINT}`, 'AGENTSHIM_IMAGE_ROUTE_UNRESOLVED')
  }
  const active = await llm.resolveModelInfo(provider, model, exec.signal)
  if (active.inputModalities === undefined || !active.inputModalities.includes('image')) {
    throw new HarnessError(`cannot deliver an image from agentshim: model "${model}" does not declare image input${PDF_TEXT_RETRY_HINT}`, 'AGENTSHIM_IMAGE_ROUTE_UNSUPPORTED')
  }
}

export async function materializeContent(
  ctx: Context,
  exec: ToolRunContext,
  content: readonly RawContentBlock[],
): Promise<ContentBlock[]> {
  const images = content.filter((block): block is RawImageBlock => block.type === 'image')
  if (images.length === 0) {
    const blocks = content as readonly ContentBlock[]
    return [...blocks]
  }
  const attachments = ctx.get('attachments')
  if (attachments === undefined) {
    throw new HarnessError(`cannot deliver an image from agentshim: no attachment service is mounted${PDF_TEXT_RETRY_HINT}`, 'AGENTSHIM_IMAGE_STORAGE_UNAVAILABLE')
  }
  await assertImageCapableRoute(ctx, exec)
  let savedRefs: readonly ImageAttachmentRef[]
  try {
    savedRefs = await admitEncodedImages(attachments, images.map(block => ({
      data: block.data,
      mediaType: block.mimeType as EncodedImageAttachment['mediaType'],
    })))
  } catch (error) {
    if (!isImageAdmissionError(error)) throw error
    switch (error.code) {
      case 'INVALID_IMAGE_BASE64':
        throw new HarnessError('agentshim returned an image block whose data is not strict base64', 'AGENTSHIM_INVALID_IMAGE_DATA', { cause: error })
      case 'TOO_MANY_IMAGES':
      case 'IMAGES_TOO_LARGE':
      case 'UNSUPPORTED_IMAGE_TYPE':
      case 'IMAGE_TOO_LARGE':
        throw new HarnessError(`${error.message}${PDF_TEXT_RETRY_HINT}`, 'AGENTSHIM_IMAGE_LIMIT_EXCEEDED', { cause: error })
      default:
        throw error
    }
  }

  const blocks: ContentBlock[] = []
  let imageIndex = 0
  for (const block of content) {
    if (block.type === 'text') {
      blocks.push({ type: 'text', text: block.text })
      continue
    }
    blocks.push({ type: 'image', attachment: savedRefs[imageIndex] as ImageAttachmentRef })
    imageIndex += 1
  }

  return blocks
}

export async function materializeReadAttachments(
  ctx: Context,
  exec: ToolRunContext,
  content: readonly RawContentBlock[],
): Promise<ImageAttachmentRef[]> {
  const blocks = await materializeContent(ctx, exec, content)
  return blocks.flatMap(block => block.type === 'image' ? [block.attachment] : [])
}
