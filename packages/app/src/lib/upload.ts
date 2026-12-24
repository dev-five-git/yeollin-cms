import { whileUploading } from './activity'
import { DEMO_MODE } from './session'

export class UploadError extends Error {
  /** The status is 0 if the server could not be reached. */
  constructor(readonly status: number) {
    super(`the server answered an upload with ${status}`)
  }
}

interface UploadOptions {
  /** Told how much has been sent, from 0 to 1. */
  onProgress?: (sent: number) => void
  signal?: AbortSignal
}

/** `fetch` cannot tell how much of a file it has sent. */
const send = <T>(
  path: string,
  body: FormData,
  { onProgress, signal }: UploadOptions,
) =>
  new Promise<T>((resolve, reject) => {
    const upload = new XMLHttpRequest()
    const fail = () => reject(new UploadError(upload.status))
    upload.open('POST', path)
    upload.responseType = 'json'
    upload.upload.addEventListener('progress', ({ loaded, total }) =>
      onProgress?.(total ? loaded / total : 0),
    )
    upload.addEventListener('load', () =>
      upload.status === 200 ? resolve(upload.response as T) : fail(),
    )
    upload.addEventListener('abort', fail)
    upload.addEventListener('error', fail)
    signal?.addEventListener('abort', () => upload.abort())
    upload.send(body)
  })

/** The demo answers `fetch` in the browser. */
async function pretend<T>(path: string, body: FormData): Promise<T> {
  const response = await fetch(path, { body, method: 'POST' })
  if (!response.ok) throw new UploadError(response.status)
  return response.json()
}

/** Sends a file as `file`, and answers what the server says about it. */
export function uploadFile<T>(
  path: string,
  file: File,
  options: UploadOptions = {},
) {
  const body = new FormData()
  body.set('file', file)
  return whileUploading(
    DEMO_MODE ? pretend<T>(path, body) : send<T>(path, body, options),
  )
}
