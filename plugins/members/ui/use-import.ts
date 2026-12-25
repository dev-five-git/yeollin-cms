import { useEffect, useRef, useState } from 'react'

import { ContentRequestError } from '@/lib/content'

import { type ImportRow, type MemberImport, request } from './api'

/** The first checks are over at once, unless many people have left. */
const PAUSES = [150, 250, 400, 700]
/** How often to ask again for an answer that got lost. */
const TRIES = 3

const wait = (time: number) =>
  new Promise<void>((resolve) => setTimeout(resolve, time))

/** The server has forgotten the file, or has started again. */
const isOver = (cause: unknown) =>
  cause instanceof ContentRequestError && cause.status === 404

/** Whether the server has answered at all. */
const isAnswer = (cause: unknown) => cause instanceof ContentRequestError

/** What became of the people after someone pressed the button that registers them. */
export type Outcome =
  /** Nobody is registered. */
  | 'failed'
  /** Someone who is in the file has joined since. */
  | 'outdated'
  /** The file was gone before anyone was registered. */
  | 'over'
  | 'registered'
  /** The file is gone, and maybe they are registered. */
  | 'unknown'
  /** The server cannot be reached. */
  | 'unsure'

/** Leads a file through the server. */
export function useImport() {
  const [state, setState] = useState<MemberImport>()
  /** What the last check has found, while another one goes on. */
  const [findings, setFindings] = useState<MemberImport>()
  const id = useRef<string>(null)
  /** Goes up when nobody waits for an answer anymore. */
  const round = useRef(0)

  useEffect(
    () => () => {
      round.current += 1
    },
    [],
  )

  const show = (next: MemberImport) => {
    id.current = next.id
    setState(next)
    if (next.status === 'checked') setFindings(next)
  }

  /** Until the check is over. Answers whether someone still waits for it. */
  const follow = async (first: MemberImport) => {
    round.current += 1
    const own = round.current
    let now = first
    show(now)
    for (let turn = 0; now.status === 'checking'; turn += 1) {
      await wait(PAUSES[Math.min(turn, PAUSES.length - 1)])
      if (own !== round.current) return false
      try {
        now = await request<MemberImport>(`/imports/${now.id}`)
      } catch (cause) {
        // One that got lost on the way does not stop the check.
        if (isAnswer(cause)) throw cause
      }
      if (own !== round.current) return false
      show(now)
    }
    return true
  }

  /** What the server knows about it, after the first answer got lost. */
  const lookUp = async (): Promise<MemberImport | undefined> => {
    for (let turn = 0; turn < TRIES;) {
      try {
        const now = await request<MemberImport>(`/imports/${id.current}`)
        if (now.status !== 'registering') return now
      } catch (cause) {
        if (isAnswer(cause)) throw cause
        turn += 1
      }
      await wait(1000)
    }
  }

  return {
    check: async () =>
      follow(
        await request<MemberImport>(`/imports/${id.current}/check`, 'POST'),
      ),
    findings,
    /** Nobody needs the file anymore. */
    forget: () => {
      round.current += 1
      const gone = id.current
      id.current = null
      setState(undefined)
      setFindings(undefined)
      if (gone) void request(`/imports/${gone}`, 'DELETE').catch(() => {})
    },
    isOver,
    /** `again` only asks what became of the first time. */
    register: async (again: boolean): Promise<[Outcome, number]> => {
      let now: MemberImport | undefined
      let lost = again
      if (!again) {
        try {
          now = await request<MemberImport>(
            `/imports/${id.current}/register`,
            'POST',
          )
        } catch (cause) {
          if (isOver(cause)) return ['over', 0]
          if (isAnswer(cause)) return ['failed', 0]
          lost = true
        }
      }
      if (lost || now?.status === 'registering') {
        try {
          now = await lookUp()
        } catch (cause) {
          return [isOver(cause) ? 'unknown' : 'unsure', 0]
        }
        if (!now) return ['unsure', 0]
      }
      if (now?.status === 'registered') {
        id.current = null
        return ['registered', now.people]
      }
      return [now?.status === 'outdated' ? 'outdated' : 'failed', 0]
    },
    start: async (rows: ImportRow[]) =>
      follow(await request<MemberImport>('/imports', 'POST', { rows })),
    state,
  }
}
