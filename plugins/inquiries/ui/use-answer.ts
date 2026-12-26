import { queryOptions, useQuery, useQueryClient } from '@tanstack/react-query'
import { useRef, useState } from 'react'

import { ContentRequestError } from '@/lib/content'
import { isEmpty } from '@/lib/content-draft'
import { mailStateQuery } from '@/lib/mail-state'
import { useNumbers } from '@/lib/make-once'
import { plainText } from '@/lib/rich-text'
import { dismissError, showToast } from '@/lib/toast'

import {
  type AnswerResponse,
  type AnswerState,
  inquiriesKey,
  type InquiryDetail,
  inquiryListKey,
  type InquiryReply,
  request,
  saveDraft,
} from './api'
import type { DetailText } from './detail-text'

const MOST_LETTERS = 10_000

/** An answer while someone writes it. */
export interface Writing {
  /** Goes away again with [취소], as the inquiry has an answer already. */
  extra: boolean
  /** The failed answer whose text it began with, which the list then leaves out. */
  from?: string
  html: string
  /** Nothing gets lost as long as it is the same. */
  start: string
  /** Another one begins with another text. */
  version: number
}

export type Asking =
  | { kind: 'restored' }
  | { kind: 'save' | 'send'; now: AnswerResponse; sure: boolean }

/** The last answer, if its mail could not be sent. */
export const failedOf = ({ replies }: Pick<AnswerState, 'replies'>) => {
  const last = replies.at(-1)
  return last?.state === 'failed' ? last : undefined
}

/** What there is to write when someone opens the inquiry. Nothing if it has its answer. */
function begin(now: AnswerState, version: number): undefined | Writing {
  const failed = failedOf(now)
  const own = (html: string, from?: string): Writing => ({
    extra: false,
    from,
    html,
    start: html,
    version,
  })
  if (now.draft) return own(now.draft.body)
  if (failed) return own(failed.body, failed.id)
  return now.replies.length === 0 ? own('') : undefined
}

/** Puts a failed answer before what someone writes, as only one mail can follow. */
const withFailed = (
  writing: Writing,
  { body, id }: InquiryReply,
  version: number,
): Writing => ({
  extra: false,
  from: id,
  html: body + writing.html,
  start: body,
  version,
})

/** What has become of the mails that the screen waits for. */
function settled(before: InquiryDetail, now: AnswerState) {
  const replies = before.replies.map(
    (own) =>
      now.replies.find(
        // One that was sent again in the meantime waits for its own mail.
        ({ createdAt, id }) => id === own.id && createdAt === own.createdAt,
      ) ?? own,
  )
  const same = replies.every(
    ({ state }, at) => state === before.replies[at].state,
  )
  const { assignee, eraseOn, state } = now
  return same ? {} : { assignee, eraseOn, replies, state }
}

/**
 * Answering an inquiry. Others may answer at the same time, and nobody can take back a mail,
 * so the server says what is there by now before anything gets lost.
 */
export function useAnswer(
  detail: InquiryDetail,
  change: (next: (now: InquiryDetail) => Partial<InquiryDetail>) => void,
  text: DetailText,
) {
  const client = useQueryClient()
  const numbers = useNumbers()
  const sending = useRef(false)
  const [writing, setWriting] = useState(() => begin(detail, 0))
  const [busy, setBusy] = useState<'save' | 'send'>()
  const [asking, setAsking] = useState<Asking>()
  const [error, setError] = useState<string>()
  /** Why the text on the screen has not gone out. */
  const [notice, setNotice] = useState<'alreadyIn' | 'answered'>()

  const failed = failedOf(detail)
  const version = (writing?.version ?? 0) + 1
  const [failedBefore, setFailedBefore] = useState(failed?.id)
  if (failed?.id !== failedBefore) {
    setFailedBefore(failed?.id)
    // Someone has to do something about it now. What they were writing beside it stays.
    if (failed) {
      setNotice(undefined)
      if (!writing || isEmpty({ html: writing.html })) {
        setWriting(begin(detail, version))
      } else if (writing.from !== failed.id) {
        setWriting(withFailed(writing, failed, version))
      }
    }
  }

  const waiting = detail.replies.filter(({ state }) => state === 'sending')
  useQuery(
    queryOptions({
      enabled: waiting.length > 0,
      gcTime: 0,
      queryFn: async () => {
        const now = await request<AnswerResponse>(`/answers/${detail.id}`)
        change((before) => settled(before, now))
        void client.invalidateQueries({ queryKey: inquiryListKey })
        return now.replies
      },
      // Another one of them does not begin with what was true of the last.
      queryKey: [
        ...inquiriesKey,
        'answers',
        detail.id,
        ...waiting.map(({ createdAt, id }) => id + createdAt),
      ],
      // A server that does not answer is asked for hours.
      refetchInterval: ({ state }) =>
        state.dataUpdateCount < 20 ? 3_000 : 60_000,
    }),
  )

  const write = (html: string) => {
    setError(undefined)
    setWriting((now) => now && { ...now, html })
  }
  const writeMore = () =>
    setWriting({ extra: true, html: '', start: '', version })
  const giveUp = () => {
    setNotice(undefined)
    setError(undefined)
    setWriting(undefined)
  }

  /** Everything but a draft of someone else that people here have not seen. */
  const take = ({ outcome, ...now }: AnswerResponse) => {
    const { draft, draftRevision, ...rest } = now
    change(() => (outcome === 'done' || !draft ? now : rest))
    void client.invalidateQueries({ queryKey: inquiryListKey })
  }

  const attempt = async (what: 'save' | 'send', work: () => Promise<void>) => {
    if (sending.current) return
    sending.current = true
    setBusy(what)
    setAsking(undefined)
    try {
      await work()
    } catch (cause) {
      const { body, status } =
        cause instanceof ContentRequestError
          ? cause
          : { body: {} as Record<string, unknown>, status: 0 }
      if (status === 404) showToast(text.gone, 'error')
      else {
        // The button goes off, and says why.
        if (status === 409) {
          await client.invalidateQueries({ queryKey: mailStateQuery.queryKey })
        }
        if (body.code === 'INVALID_FIELDS') setError(text.tooLong)
        showToast(what === 'save' ? text.saveFailed : text.sendFailed, 'error')
      }
    }
    sending.current = false
    setBusy(undefined)
  }

  /** Whether the server would refuse the text. */
  const refuse = (html: string, needed: boolean) => {
    const problem =
      needed && isEmpty({ html })
        ? text.empty
        : [...plainText({ html })].length > MOST_LETTERS
          ? text.tooLong
          : undefined
    setError(problem)
    return problem !== undefined
  }

  /** Sends it with the draft that this screen has. One that is empty is nothing to lose. */
  const post = async (
    revision: number,
    work: (revision: number) => Promise<AnswerResponse>,
  ) => {
    const now = await work(revision)
    return now.outcome === 'draftChanged' && !now.draft
      ? work(now.draftRevision)
      : now
  }

  /** Answers false if the text needs another look. */
  const save = (seen?: AnswerResponse) => {
    if (!writing || refuse(writing.html, false)) return false
    const { html } = writing
    void attempt('save', async () => {
      const now = await post(
        seen?.draftRevision ?? detail.draftRevision,
        (revision) => saveDraft(detail.id, { html }, revision),
      )
      if (now.outcome === 'draftChanged') {
        setAsking({ kind: 'save', now, sure: false })
        return
      }
      take(now)
      dismissError()
      showToast(now.draft ? text.saved : text.savedEmpty)
      if (now.draft) {
        setWriting(
          (own) =>
            own && { ...own, extra: false, from: undefined, start: html },
        )
      } else setWriting(begin({ ...detail, ...now }, version))
    })
    return true
  }

  const send = (seen?: AnswerResponse, sure = false) => {
    if (!writing || refuse(writing.html, true)) return false
    if (failed?.failure === 'restored' && !sure) {
      setAsking({ kind: 'restored' })
      return true
    }
    const body = { html: writing.html }
    void attempt('send', async () => {
      const now = await post(
        seen?.draftRevision ?? detail.draftRevision,
        (draftRevision) =>
          failed
            ? request<AnswerResponse>(`/answers/${failed.id}/send`, 'POST', {
                body,
                draftRevision,
              })
            : request<AnswerResponse>(
                '/answers',
                'POST',
                {
                  body,
                  draftRevision,
                  inquiryId: detail.id,
                  lastReplyId: detail.replies.at(-1)?.id,
                },
                numbers.now,
              ),
      )
      if (now.outcome === 'draftChanged') {
        setAsking({ kind: 'send', now, sure })
        return
      }
      take(now)
      dismissError()
      const failedNow = failedOf(now)
      if (now.outcome === 'done') {
        numbers.next()
        setNotice(undefined)
        setWriting(begin(now, version))
        showToast(text.sent)
      } else if (now.outcome === 'alreadySent') {
        numbers.next()
        setWriting({
          ...writing,
          extra: !failedNow,
          // It is the same answer, only a later version.
          from: failedNow?.id,
          version,
        })
        setNotice(failedNow ? undefined : 'alreadyIn')
      } else {
        // Someone else has sent one, or a mail has failed since.
        setWriting(
          failedNow
            ? withFailed(writing, failedNow, version)
            : { ...writing, extra: false },
        )
        setNotice(failedNow ? undefined : 'answered')
      }
    })
    return true
  }

  return {
    asking,
    busy,
    changed: writing !== undefined && writing.html !== writing.start,
    error,
    failed,
    giveUp,
    notice,
    save,
    send,
    stopAsking: () => setAsking(undefined),
    write,
    writeMore,
    writing,
  }
}

export type Answering = ReturnType<typeof useAnswer>
