import type { ReactNode } from 'react'

import type { BadgeProps } from '@/components/common/Badge'
import type { ContentEntry, OwnValues } from '@/lib/content'

import type { EditorWords } from './editor-words'
import type { ContentText } from './list-words'

/** What the parts of a plugin work with. */
export interface OwnTools {
  /** Other values, or what makes them from the present ones. */
  change: (next: OwnValues | ((current: OwnValues) => OwnValues)) => void
  /** Reasons of the server by the name of the value. */
  errors: Record<string, string>
  /** Name of the person who saved it last. */
  editor?: string
  /** Nothing for a new one. */
  entry: ContentEntry | null
  /** Nobody can change it until someone has decided about it. */
  locked: boolean
  /** Puts what the server has answered in place of everything on the screen. */
  replace: (answer: unknown) => void
  values: OwnValues
  /** Nobody can save or leave unasked while something is on its way. */
  wait: (waiting: boolean) => void
}

/** For content that someone else approves before visitors see it. */
export interface ApprovalWords {
  ask: string
  askAgain: string
  asked: string
  cancel: string
  cancelFailed: string
  cancelled: string
}

/** Asked before changes reach visitors that nobody has approved. */
export interface ChangesQuestion {
  confirm: string
  /** Who made the changes, and when. */
  name: string
  note: string
  title: string
}

/** What a plugin adds to the editor for content that only it has an API for. */
export interface OwnEditor {
  /** Set if people ask for an approval instead of publishing. */
  approval?: ApprovalWords
  /** State of changes that visitors do not see yet, next to the one of the entry. */
  changesOf?: (
    entry: ContentEntry,
  ) => { label: string; tone: BadgeProps['tone'] } | undefined
  /**
   * Asks before saving shows changes to visitors that nobody has approved, as nobody
   * has to any more.
   */
  confirmChanges?: (entry: ContentEntry, editor: string) => ChangesQuestion
  /** In place of the card about the publication. */
  cards: (tools: OwnTools) => ReactNode
  /** Below the texts, for what every language shares. */
  fields?: (tools: OwnTools) => ReactNode
  /** What deleting it changes on the site. Empty if it is nothing. */
  deletionEffect: (entry: ContentEntry) => string
  /** Its values in words, to compare two versions. Always in the same order. */
  describe: (values: OwnValues) => { label: string; value: string }[]
  /** Values of a new entry. */
  initial: OwnValues
  /** Reads an answer of the server. The same function in every render. */
  parse: (value: unknown) => ContentEntry | null
  /** What a new entry needs besides its values, such as where it belongs. */
  place: Record<string, unknown>
  /** What people should know before they go on, above everything else. */
  notice?: (entry: ContentEntry) => ReactNode
  /** Reasons of the server that are about no field, by its code. */
  reasons?: Record<string, string>
  /** What the server takes for the values, if they are more than it needs. */
  request?: (values: OwnValues) => Record<string, unknown>
  /** What the server means by a code, and which value it is about. */
  refusals: (
    entry: ContentEntry | null,
    values: OwnValues,
  ) => Record<string, { message: string; value: string }>
  statusOf: (entry: ContentEntry) => {
    label: string
    tone: BadgeProps['tone']
  }
  /** Words of the dialogs that are the same in the list. */
  shared: ContentText
  /** What one entry is called in a sentence. */
  thing: string
  /** Where it says something else than for pages. */
  words: (entry: ContentEntry | null, values: OwnValues) => Partial<EditorWords>
}
