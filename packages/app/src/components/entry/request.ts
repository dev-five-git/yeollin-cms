import { isRecord, requestError } from '@/lib/content'
import type { RequestNumber } from '@/lib/make-once'

/** Sends a request below an address, and fails with what the server says about it. */
export const requestTo =
  (address: string) =>
  async <T>(
    path: string,
    method = 'GET',
    body?: object,
    number?: RequestNumber,
  ): Promise<T> => {
    const response = await fetch(`${address}${path}`, {
      body: body && JSON.stringify(body),
      headers: body && { 'Content-Type': 'application/json', ...number },
      method,
    })
    if (!response.ok) throw await requestError(response, 'The request failed.')
    const answer: unknown = await response.json()
    if (!isRecord(answer)) throw new Error('The server returned invalid data.')
    return answer as T
  }
export type EntryRequest = ReturnType<typeof requestTo>

/**
 * Thrown for a new one that the server has, but not with everything that was sent. The
 * editor takes `item`, so that saving again goes on with it. `cause` is what went wrong.
 */
export class SavedInPart extends Error {
  constructor(
    readonly item: object,
    cause: unknown,
  ) {
    super('Only saved in part', { cause })
  }
}
