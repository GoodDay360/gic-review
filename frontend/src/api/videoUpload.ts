/**
 * Chunked video upload. The backend opens a YouTube upload session, then the file goes up in
 * `chunk_size` pieces; the backend streams each piece straight to YouTube, so the server needs
 * no memory or disk for the file and any size YouTube accepts works. A failed piece is retried
 * from wherever YouTube says it got to.
 */
import { API_BASE_URL } from '@/config'

import { ApiError, api } from './client'
import type { Video, VideoUploadState } from './types'

export interface VideoUploadMeta {
  subject_id: number
  title: string
  description: string | null
  language_id: number
  sort_order: number
  is_published: boolean
}

const MAX_RETRIES = 6

/** PUT one piece; resolves with the upload's new state. */
function putPiece(
  uploadId: string,
  offset: number,
  piece: Blob,
  onProgress: (loaded: number) => void,
  signal: AbortSignal,
): Promise<VideoUploadState> {
  return new Promise((resolve, reject) => {
    const xhr = new XMLHttpRequest()
    xhr.open(
      'PUT',
      `${API_BASE_URL}/admin/videos/uploads/${encodeURIComponent(uploadId)}?offset=${offset}`,
    )
    xhr.withCredentials = true
    xhr.setRequestHeader('Accept', 'application/json')
    xhr.setRequestHeader('Content-Type', 'application/octet-stream')
    xhr.upload.onprogress = (e) => onProgress(e.loaded)
    const abort = () => xhr.abort()
    signal.addEventListener('abort', abort, { once: true })
    xhr.onloadend = () => signal.removeEventListener('abort', abort)
    xhr.onload = () => {
      if (xhr.status >= 200 && xhr.status < 300) {
        resolve(JSON.parse(xhr.responseText) as VideoUploadState)
        return
      }
      let message = `Upload failed (HTTP ${xhr.status})`
      let code = 'http_error'
      try {
        const body = JSON.parse(xhr.responseText)
        message = body?.error?.message ?? message
        code = body?.error?.code ?? code
      } catch {
        /* not JSON */
      }
      reject(new ApiError(xhr.status, code, message))
    }
    xhr.onerror = () => reject(new ApiError(0, 'network_error', 'Upload interrupted'))
    xhr.onabort = () => reject(new DOMException('Upload cancelled', 'AbortError'))
    xhr.send(piece)
  })
}

const wait = (ms: number) => new Promise((r) => setTimeout(r, ms))

/** Errors worth retrying: network trouble, timeouts, server/YouTube hiccups, offset mismatch. */
function retryable(err: unknown) {
  if (!(err instanceof ApiError)) return false
  return err.status === 0 || err.status === 408 || err.status === 409 || err.status >= 500
}

/**
 * Upload `file` to YouTube through the backend and create the video.
 * `onProgress` gets 0..1; aborting `signal` cancels the upload session.
 */
export async function uploadVideo(
  file: File,
  meta: VideoUploadMeta,
  onProgress: (fraction: number) => void,
  signal: AbortSignal,
): Promise<Video> {
  let state = await api.post<VideoUploadState>('/admin/videos/uploads', {
    ...meta,
    size: file.size,
    content_type: file.type || 'video/*',
  })
  const id = state.upload_id
  try {
    let failures = 0
    while (!state.done) {
      if (signal.aborted) throw new DOMException('Upload cancelled', 'AbortError')
      const start = state.received
      const piece = file.slice(start, Math.min(start + state.chunk_size, file.size))
      try {
        state = await putPiece(
          id,
          start,
          piece,
          (loaded) => onProgress((start + loaded) / file.size),
          signal,
        )
        failures = 0
        onProgress(state.received / file.size)
      } catch (err) {
        if (signal.aborted || !retryable(err) || ++failures > MAX_RETRIES) throw err
        await wait(Math.min(30_000, 1000 * 2 ** failures))
        // Ask where YouTube got to, then continue from there.
        try {
          state = await api.get<VideoUploadState>(`/admin/videos/uploads/${encodeURIComponent(id)}`)
        } catch {
          /* still unreachable: the next attempt retries */
        }
      }
    }
  } catch (err) {
    if (signal.aborted) {
      api.delete(`/admin/videos/uploads/${encodeURIComponent(id)}`).catch(() => {})
    }
    throw err
  }
  if (!state.video) throw new ApiError(500, 'upload_error', 'The upload finished without a video')
  return state.video
}
