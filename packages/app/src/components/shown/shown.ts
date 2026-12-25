import type { EntryItem } from '@/components/entry/EntryEditor'

export const SHOWINGS = ['planned', 'shown', 'ended'] as const
/** Where something is in its days on the site. */
export type Showing = (typeof SHOWINGS)[number]

export const SHOWING_TONES = {
  ended: 'neutral',
  planned: 'primary',
  shown: 'success',
} as const

/** What a site shows from one day to another, such as a banner. */
export interface ShownItem extends EntryItem {
  /** Nothing if it stays. */
  endsOn: string | null
  showing: Showing
  startsOn: string
  /** Set while it does not show, whatever its days are. */
  stopped: {
    at: string
    /** Username. */
    by: string
    /** It came back from the trash like this. */
    restored: boolean
  } | null
}

/** The days of something while someone edits them. */
export interface Days {
  /** Empty if it stays. */
  endsOn: string
  /** Empty for the day on which someone saves it. */
  startsOn: string
}

/** Whether someone can show it again, as its last day is not over. */
export const canShowAgain = (
  { endsOn, stopped }: Pick<ShownItem, 'endsOn' | 'stopped'>,
  today: string,
) => Boolean(stopped) && (!endsOn || endsOn >= today)

/** The rule of the server for links, to answer before anything is sent. */
export const isAddress = (link: string) =>
  /^(https?:|mailto:|tel:)/i.test(link) || /^\/(?![/\\])/.test(link)
