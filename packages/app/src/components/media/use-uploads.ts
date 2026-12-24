'use client'

import { useQueryClient } from '@tanstack/react-query'
import { useEffect, useRef, useState } from 'react'

import { dashboardQuery } from '@/lib/dashboard'
import {
  formatOfFile,
  MediaError,
  mediaListKey,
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
  reason: keyof MediaText['reasons']
}

const NAMED = 5

function reasonOf(cause: unknown): Failure['reason'] {
  const status = cause instanceof MediaError ? cause.status : 0
  if (status === 413) return 'large'
  return status === 415 ? 'type' : 'failed'
}

/** Uploads files one after another and says at the end how it went. */
export function useUploads(limitMegabytes: number, text: MediaText) {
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

  const drop = (id: number) =>
    setUploads((list) => list.filter((upload) => upload.id !== id))

  const report = (done: number, failures: Failure[]) => {
    if (failures.length === 0) {
      if (done) showToast(text.uploaded(done))
      return
    }
    const lines = failures
      .slice(0, NAMED)
      .map(
        ({ name, reason }) =>
          `${name}: ${text.reasons[reason](limitMegabytes)}`,
      )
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
          state.failures.push({ name: file.name, reason: reasonOf(cause) })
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
      const reason = !formatOfFile(file)
        ? 'type'
        : file.size > limitMegabytes * 1024 * 1024
          ? 'large'
          : file.size === 0
            ? 'empty'
            : null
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
