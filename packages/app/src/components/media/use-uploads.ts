'use client'

import { useQueryClient } from '@tanstack/react-query'
import { useEffect, useRef, useState } from 'react'

import { dashboardQuery } from '@/lib/dashboard'
import {
  formatOfFile,
  kindOfFormat,
  MediaError,
  type MediaKind,
  mediaListKey,
  OLD_FORMATS,
  uploadMedia,
} from '@/lib/media'
import { showToast } from '@/lib/toast'

import type { MediaText } from './media-text'

export interface Upload {
  file: File
  id: number
  /** In percent, or null while other files go first. */
  progress: number | null
}

interface Failure {
  name: string
  reason: string
}

const NAMED = 5

/** Uploads files one after another and says at the end how it went. */
export function useUploads(
  /** In megabytes. */
  limits: Record<MediaKind, number>,
  text: MediaText,
) {
  const queryClient = useQueryClient()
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
    text.reasons.large(limits[kindOfFormat(formatOfFile(file)) ?? 'document'])

  /** Why the server would refuse a file, as far as this page can tell. */
  const refusalOf = (file: File) => {
    const format = formatOfFile(file)
    const kind = kindOfFormat(format)
    if (OLD_FORMATS[format]) return text.reasons.old(OLD_FORMATS[format])
    if (!kind) return text.reasons.type
    if (file.size > limits[kind] * 1024 * 1024) return tooLarge(file)
    return file.size === 0 ? text.reasons.empty : null
  }

  const reasonOf = (cause: unknown, file: File) => {
    const status = cause instanceof MediaError ? cause.status : 0
    if (status === 413) return tooLarge(file)
    return status === 415 ? text.reasons.type : text.reasons.failed
  }

  const drop = (id: number) =>
    setUploads((list) => list.filter((upload) => upload.id !== id))

  const report = (done: number, failures: Failure[]) => {
    if (failures.length === 0) {
      if (done) showToast(text.uploaded(done))
      return
    }
    const lines = failures
      .slice(0, NAMED)
      .map(({ name, reason }) => `${name}: ${reason}`)
    showToast(
      [
        done
          ? text.partly(done, failures.length)
          : text.failures(failures.length),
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
        await uploadMedia(file, {
          onProgress: show,
          signal: controller.signal,
        })
        state.done += 1
        queryClient.removeQueries({
          queryKey: dashboardQuery.queryKey,
          type: 'inactive',
        })
        // The file takes the place of its card without a gap.
        await queryClient.invalidateQueries({ queryKey: mediaListKey })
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
    for (const file of files) {
      const reason = refusalOf(file)
      if (reason) state.failures.push({ name: file.name, reason })
      else {
        state.lastId += 1
        accepted.push({ file, id: state.lastId, progress: null })
      }
    }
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
