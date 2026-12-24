import type { Delivery } from './api'
import type { WebhooksText } from './webhooks-text'

export const TONES = {
  dead_letter: 'error',
  delivered: 'success',
  pending: 'info',
} as const

const failureOf = (
  { failure, responseStatus }: Delivery,
  { failures }: WebhooksText,
) => {
  const words = failures[failure ?? ''] ?? failures.failed
  return failure === 'status' && responseStatus !== null
    ? {
        attempted: true,
        long: words.long.replace('{status}', String(responseStatus)),
        short: String(responseStatus),
      }
    : words
}

/** The latest delivery in the list, such as 성공 · 200. */
export function latestWords(delivery: Delivery, text: WebhooksText) {
  const { responseStatus, status } = delivery
  const detail =
    status === 'delivered'
      ? responseStatus
      : status === 'dead_letter' && failureOf(delivery, text).short
  return [text.results[status], detail].filter(Boolean).join(' · ')
}

/** What the history tells about a delivery, such as 시간 초과 · 5번 시도. */
export function noteOf(delivery: Delivery, text: WebhooksText) {
  const { attempts, responseStatus, status } = delivery
  if (status === 'delivered') return String(responseStatus ?? '-')
  if (status === 'pending') {
    return attempts > 0 ? text.retrying(attempts + 1) : '-'
  }
  const { attempted, long } = failureOf(delivery, text)
  return attempted ? `${long} · ${text.attempts(attempts)}` : long
}
