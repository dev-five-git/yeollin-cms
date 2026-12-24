'use client'

import { useEffect, useRef, useState } from 'react'

import {
  type FileKind,
  formatOfFile,
  kindOfFormat,
  OLD_FORMATS,
} from '@/lib/files'
import { showToast } from '@/lib/toast'
import { UploadError, uploadFile } from '@/lib/upload'

export interface Upload {
  file: File
  id: number
  /** In percent, or null while other files go first. */
  progress: number | null
}

export interface UploadWords {
  failures: (count: number) => string
  /** For both at once. Without it, refused files do not wait for the others. */
  partly?: (done: number, left: number) => string
  reasons: {
    empty: string
    failed: string
    /** There is no room for it. */
    full?: string
    large: (megabytes: number) => string
    old: (format: string) => string
    type: string
  }
  uploaded?: (count: number) => string
}

interface Failure {
  name: string
  reason: string
}

const NAMED = 5

/** Uploads files one after another and says at the end how it went. */
export function useUploads<T>({
  limits,
  onSent,
  path,
  room = Infinity,
  words,
}: {
  /** In megabytes. */
  limits: Record<FileKind, number>
  /** Shows the file, which takes the place of its card without a gap. */
  onSent: (answer: T) => Promise<void> | void
  path: string
  /** How many files it can still have, with those on their way. */
  room?: number
  words: UploadWords
}) {
  const [uploads, setUploads] = useState<Upload[]>([])
  // The loop goes on while the page renders, and reads what is added meanwhile.
  const queue = useRef({
    controller: new AbortController(),
    current: 0,
    done: 0,
    failures: [] as Failure[],
    lastId: 0,
    running: false,
    waiting: [] as Upload[],
  })

  useEffect(() => {
    const state = queue.current
    return () => {
      state.waiting = []
      state.controller.abort()
    }
  }, [])

  const tooLarge = (file: File) =>
    words.reasons.large(limits[kindOfFormat(formatOfFile(file)) ?? 'document'])

  /** Why the server would refuse a file, as far as this page can tell. */
  const refusalOf = (file: File) => {
    const format = formatOfFile(file)
    const kind = kindOfFormat(format)
    if (OLD_FORMATS[format]) return words.reasons.old(OLD_FORMATS[format])
    if (!kind) return words.reasons.type
    if (file.size > limits[kind] * 1024 * 1024) return tooLarge(file)
    return file.size === 0 ? words.reasons.empty : null
  }

  const reasonOf = (cause: unknown, file: File) => {
    const status = cause instanceof UploadError ? cause.status : 0
    if (status === 413) return tooLarge(file)
    return status === 415 ? words.reasons.type : words.reasons.failed
  }

  const drop = (id: number) =>
    setUploads((list) => list.filter((upload) => upload.id !== id))

  const report = (done: number, failures: Failure[]) => {
    if (failures.length === 0) {
      if (done && words.uploaded) showToast(words.uploaded(done))
      return
    }
    const lines = failures
      .slice(0, NAMED)
      .map(({ name, reason }) => `${name}: ${reason}`)
    showToast(
      [
        done && words.partly
          ? words.partly(done, failures.length)
          : words.failures(failures.length),
        ...lines,
        ...(failures.length > NAMED ? ['…'] : []),
      ].join('\n'),
      'error',
    )
  }

  const run = async () => {
    const state = queue.current
    state.running = true
    for (
      let next = state.waiting.shift();
      next !== undefined;
      next = state.waiting.shift()
    ) {
      const { file, id } = next
      const controller = new AbortController()
      state.controller = controller
      state.current = id
      const show = (sent: number) =>
        setUploads((list) =>
          list.map((upload) =>
            upload.id === id
              ? { ...upload, progress: Math.round(sent * 100) }
              : upload,
          ),
        )
      show(0)
      try {
        const answer = await uploadFile<T>(path, file, {
          onProgress: show,
          signal: controller.signal,
        })
        state.done += 1
        await onSent(answer)
      } catch (cause) {
        if (!controller.signal.aborted)
          state.failures.push({
            name: file.name,
            reason: reasonOf(cause, file),
          })
      }
      drop(id)
    }
    state.running = false
    report(state.done, state.failures)
    state.done = 0
    state.failures = []
  }

  const add = (files: File[]) => {
    const state = queue.current
    const accepted: Upload[] = []
    const refused: Failure[] = []
    for (const file of files) {
      const reason =
        refusalOf(file) ??
        (uploads.length + accepted.length < room
          ? null
          : (words.reasons.full ?? null))
      if (reason) refused.push({ name: file.name, reason })
      else {
        state.lastId += 1
        accepted.push({ file, id: state.lastId, progress: null })
      }
    }
    if (words.partly) state.failures.push(...refused)
    else if (refused.length > 0) report(0, refused)
    state.waiting.push(...accepted)
    setUploads((list) => [...list, ...accepted])
    if (!state.running) void run()
  }

  const cancel = (id: number) => {
    const state = queue.current
    state.waiting = state.waiting.filter((upload) => upload.id !== id)
    if (state.current === id) state.controller.abort()
    drop(id)
  }

  return { add, cancel, uploads }
}
