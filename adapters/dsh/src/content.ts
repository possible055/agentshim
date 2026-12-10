import type { Context } from '@deepseek-ai/cordis'
import { isImageAdmissionError } from '@deepseek-ai/dsh-attachment'
import type { ImageAttachmentRef, ImageMediaType } from '@deepseek-ai/dsh-attachment'
import { HarnessError } from '@deepseek-ai/dsh-llm'
import type { ToolRunContext } from '@deepseek-ai/dsh-tools'
import type { NativeImage } from './native.ts'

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

export async function materializeReadAttachments(
  ctx: Context,
  exec: ToolRunContext,
  images: readonly NativeImage[],
): Promise<ImageAttachmentRef[]> {
  if (images.length === 0) return []
  const attachments = ctx.get('attachments')
  if (attachments === undefined) {
    throw new HarnessError(`cannot deliver an image from agentshim: no attachment service is mounted${PDF_TEXT_RETRY_HINT}`, 'AGENTSHIM_IMAGE_STORAGE_UNAVAILABLE')
  }
  await assertImageCapableRoute(ctx, exec)
  try {
    const refs = await attachments.saveImages(images.map(image => ({
      data: image.data,
      mediaType: image.mimeType as ImageMediaType,
    })))
    return [...refs]
  } catch (error) {
    if (!isImageAdmissionError(error)) throw error
    switch (error.code) {
      case 'TOO_MANY_IMAGES':
      case 'IMAGES_TOO_LARGE':
      case 'UNSUPPORTED_IMAGE_TYPE':
      case 'IMAGE_TOO_LARGE':
        throw new HarnessError(`${error.message}${PDF_TEXT_RETRY_HINT}`, 'AGENTSHIM_IMAGE_LIMIT_EXCEEDED', { cause: error })
      default:
        throw error
    }
  }
}
