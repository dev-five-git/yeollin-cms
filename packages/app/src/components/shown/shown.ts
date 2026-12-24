import { type ContentEntry, isRecord, requestError } from '@/lib/content'
import type { ContentEdit } from '@/lib/content-edit'

export const SHOWINGS = ['planned', 'shown', 'ended'] as const
/** Where something is in its days on the site. */
export type Showing = (typeof SHOWINGS)[number]

export const SHOWING_TONES = {
  ended: 'neutral',
  planned: 'primary',
  shown: 'success',
} as const

/** What a site shows from one day to another, such as a banner. */
export interface ShownItem {
  contentEdit: ContentEdit
  /** Nothing if it stays. */
  endsOn: string | null
  id: string
  languages: ContentEntry['languages']
  optionsEdit: ContentEdit
  showing: Showing
  sourceRevision: number
  startsOn: string
  /** Set while it does not show, whatever its days are. */
  stopped: {
    at: string
    /** Username. */
    by: string
    /** It came back from the trash like this. */
    restored: boolean
  } | null
  updatedAt: string
  /** Username. */
  updatedBy: string
}

/** The days of something while someone edits them. */
export interface Days {
  /** Empty if it stays. */
  endsOn: string
  /** Empty for the day on which someone saves it. */
  startsOn: string
}

/** Sends a request below an address, and fails with what the server says about it. */
export const requestTo =
  (address: string) =>
  async <T>(path: string, method = 'GET', body?: object): Promise<T> => {
    const response = await fetch(`${address}${path}`, {
      body: body && JSON.stringify(body),
      headers: body ? { 'Content-Type': 'application/json' } : undefined,
      method,
    })
    if (!response.ok) throw await requestError(response, 'The request failed.')
    const answer: unknown = await response.json()
    if (!isRecord(answer)) throw new Error('The server returned invalid data.')
    return answer as T
  }
export type ShownRequest = ReturnType<typeof requestTo>

/** Whether someone can show it again, as its last day is not over. */
export const canShowAgain = (
  { endsOn, stopped }: Pick<ShownItem, 'endsOn' | 'stopped'>,
  today: string,
) => Boolean(stopped) && (!endsOn || endsOn >= today)

/** The rule of the server for links, to answer before anything is sent. */
export const isAddress = (link: string) =>
  /^(https?:|mailto:|tel:)/i.test(link) || /^\/(?![/\\])/.test(link)
