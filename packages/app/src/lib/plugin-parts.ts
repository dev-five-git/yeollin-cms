import type { ComponentType } from 'react'

import type { DemoDisposalKind, DemoServer, DemoTrashKind } from './demo'
import type { Locale } from './locale'
import type { LiveLinks } from './menu'
import type { Names } from './names'
import type { Plugin } from './plugins'

/**
 * What a plugin can bring besides its pages: one file in its `ui/` for each, with
 * an export of the same name. The other screens only know the plugins that are
 * part of the build, so nothing of a plugin stays behind when it is left out.
 */

/** Something that happened, as the activity log keeps it. */
export interface ActivityRecord {
  /** Username. Null for the server, and for visits of nobody known. */
  actor: string | null
  /** When it happened. */
  createdAt?: string
  name: string
  payload: Record<string, unknown>
  /** What it was about, as it was called then. */
  subject?: string | null
}

/** Names by username. Null for accounts without a name. */
export type People = Record<string, string | null>

export interface Described {
  /** Who did it, where that is neither an administrator nor the server. */
  by?: string
  /** What someone looked for, for files. */
  conditions?: string
  /** What people should know about records like this one. */
  hint?: string
  /** What else there is to tell, below the notes. */
  more?: SettingNote[]
  /** Numbers of the responses in a file. */
  numbers?: { count: number; list: string }
  /** What changed, or why. One line each where there is room. */
  notes: string[]
  /** A page that tells more. */
  open?: { href: string; label: string }
  /** The same in one line, or empty if there is nothing to tell. */
  short: string
  /** What it was done to, without how many there were. */
  subject: string
  /** The same in the list. */
  target: string
}

/** A setting with its values before and after. */
export interface SettingChange {
  after: unknown
  before: unknown
  key: string
}

export interface SettingNote {
  label: string
  value: string
}

/** How to put a setting into words. */
export interface SettingWords {
  label: string
  /** Several notes, for a list whose items came and went. */
  notes?: (change: SettingChange) => SettingNote[]
  /** Instead of off and on. */
  switch?: { off: string; on: string }
  /** Right after a number. */
  unit?: string
  /** Whether the label says nothing that the value does not. */
  unnamed?: boolean
  /** For values that are neither a number nor a switch. A text may stand for itself. */
  words?: (value: unknown) => string
}

/** What a plugin can use to describe its events. */
export interface ActivityTools {
  /** Settings of something. Without words of their own they show their keys. */
  configured: (
    kind: string,
    title: string,
    changes: SettingChange[],
  ) => Described
  /**
   * Adds how much was in a file, and why someone made it. `words` are for files of
   * something else than responses.
   */
  file: (
    described: Described,
    words?: { conditions?: string[]; count: (count: number) => string },
  ) => Described
  locale: Locale
  /** What it was done to, and what changed. */
  on: (
    kind: string,
    title: string,
    notes?: string[],
    short?: string,
  ) => Described
  /** Someone with name and username, such as 김하늘 (kimsky). */
  person: (username: unknown) => string
  /** Every plugin of the build. */
  plugins: Plugin[]
  /** A moment in the time of the site, such as 2026-12-20 09:00. */
  time: (moment: string) => string
}

/** Words for the entries of a collection. */
export interface EntryWords {
  /** What people call one of them. */
  name: Record<Locale, string>
  /** What only the plugin can tell about one, such as where it is. */
  notes?: (entry: Record<string, unknown>) => string[]
}

/** `ui/activity.ts`: words for what the activity log keeps about a plugin. */
export interface PluginActivity {
  /** What people only do with this plugin, by the name in the filter of the log. */
  actions?: readonly string[]
  /** An event of this plugin, or nothing if its name says it all. */
  describe?: (
    record: ActivityRecord,
    tools: ActivityTools,
  ) => Described | undefined
  /** By collection, for the content of this plugin. Its events come from the core. */
  entries?: Record<string, EntryWords>
  /** Those inside of another one, such as `texts.en.address`. */
  settingIn?: (key: string, locale: Locale) => SettingWords | undefined
  /** By key, for its settings and what else it tells with `configured`. */
  settings?: (locale: Locale) => Record<string, SettingWords>
  /** What the settings are of, where the title of the plugin would not fit. */
  settingsOf?: Record<Locale, string>
  /** The events that webhooks can send, in the order in which people choose them. */
  webhookEvents?: WebhookEvent[]
}

/** Something that a webhook can tell another service. */
export interface WebhookEvent {
  /** Of the event on the server, such as `content.published`. */
  name: string
  /** What people should know when they choose it. */
  note?: Record<Locale, string>
  /** Where there is little room. */
  short: Record<Locale, string>
  /** When it is sent. */
  when: Record<Locale, string>
}

/** `ui/demo.ts`: answers in place of the server, for the demo in the browser. */
export type PluginDemo = (server: DemoServer) => DemoAnswers

/** A kind of mail that a plugin sends, with what it says at first. */
export interface DemoMail {
  /** What the history says of those that people send again on a page of the plugin. */
  againAt?: Record<'possible' | 'replaced', Record<Locale, string>>
  first: Record<Locale, { body: string; title: string }>
  id: string
  /** Everyone gets it in the default language. */
  inDefaultLanguage?: boolean
  name: Record<Locale, string>
  /** Who gets it and when. */
  note: Record<Locale, string>
  /** Those in the history that belong to what the plugin has. */
  sent?: () => DemoSentMail[]
  /** What is different in every mail. */
  values: {
    example: Record<Locale, string>
    key: string
    name: Record<Locale, string>
    needed: boolean
  }[]
}

export interface DemoSentMail {
  /** Sends the same mail once more. */
  again: () => void
  attempts: number
  createdAt: string
  id: string
  /** Where someone can send it with another text. */
  page: string
  /** Why it failed, as the server calls it. */
  reason: string | null
  /** The whole address. */
  recipient: string
  status: 'failed' | 'replaced' | 'sending' | 'sent'
}

export interface DemoAnswers {
  /** What it sends by mail, if the build has a plugin for that. */
  mails?: DemoMail[]
  /** Texts move when the site gets another default language. */
  changeDefaultLanguage?: (from: string, to: string) => void
  /** Nothing for what is not an address of the plugin. */
  answer?: (
    request: DemoRequest,
  ) => Promise<Response> | Response | null | undefined
  /** Its personal data that goes one day. */
  disposalKinds?: DemoDisposalKind[]
  /** Entries that can be searched, and that can refer to files. */
  documents?: () => DemoDocument[]
  /** Names that follow the default language, to be changed in place. */
  names?: () => Names[]
  people?: () => People
  /** For the activity log. */
  records?: DemoRecord[]
  /** Set by the plugin that brings back what people delete. */
  restoresDeleted?: boolean
  /** The settings to begin with. */
  settings?: Record<string, unknown>
  /** When its shortcuts come and go. */
  shortcutHelp?: Record<Locale, string>
  /** For the dashboard. */
  shortcuts?: () => DemoShortcut[]
  /** What it puts into the trash. */
  trashKinds?: DemoTrashKind[]
  /** For the dashboard. */
  widgets?: DemoWidget[]
}

export interface DemoRequest {
  body: Record<string, unknown>
  /** A file on its way to the server. */
  file: File | null
  method: string
  path: string
  url: URL
}

export interface DemoDocument {
  collection: string
  id: string
  /** What people call the collection. */
  label: Record<Locale, string>
  /** How far it is in each language, also in those that the site had before. */
  languages: { locale: string; state: string }[]
  /** Everything that it is made of, such as the references of its files. */
  source: string
  status: 'draft' | 'published'
  /** What is written in each language of the site, the default one first. */
  texts: { locale: string; text: string; title: string }[]
  title: string
  updatedAt: string
}

export interface DemoRecord extends ActivityRecord {
  action: string
  address?: string | null
  /** How long ago. */
  hours: number
  kind: 'access' | 'change' | 'personal'
}

export interface DemoWidget {
  /** Left out for a chart. */
  data?: () => { note: Record<Locale, string> | null; value: number }
  id: string
  /** What people should know about the count of a chart. */
  note?: Record<Locale, string>
  /** Whether there is something to show at the moment. Left out if there always is. */
  offered?: () => boolean
  /** What a chart adds up, for its details. */
  parts?: () => {
    items: { id: string; name: Record<Locale, string> }[]
    title: Record<Locale, string>
  }
  /** Left out for a chart, which has a page of its own. */
  path?: string
  /** What the chart counts. */
  subject?: Record<Locale, string>
  title: Record<Locale, string>
  unit: Record<Locale, string>
}

/** A link for the shortcuts of the dashboard, which belongs to something. */
export interface DemoShortcut {
  address: string
  id: string
  /** What it belongs to, such as "board". */
  kind: Record<Locale, string>
  name: Record<Locale, string>
  /** What that board is called. */
  owner: Record<Locale, string>
}

/**
 * `ui/home.ts`: what the first page of the admin is called. The page itself is
 * `app/home/page.tsx`.
 */
export interface PluginHome {
  title: Record<Locale, string>
}

/** `ui/menu.ts`: what the menu and the setting to hide the plugin from it need. */
export interface PluginMenu {
  /**
   * Links in place of its first page, if they depend on what is in the database. Made
   * with `liveLinks`.
   */
  live?: LiveLinks
  /** What it has with a name in every language, which follows the default one. */
  named?: Record<Locale, string>[]
  /** What goes on as before. */
  stays: Record<Locale, string>
}

/** `ui/images.ts`: where people pick the images of what they write. */
export interface ImageLibrary {
  Picker: ComponentType<ImagePickerProps>
  /** Where the browser finds an image. */
  addressOf: (reference: string) => string
  /** Whether content needs a description of its images to be public. */
  useAltRequired: () => boolean
  /** Nothing until it is known. */
  useImageInfo: (
    reference: string,
  ) => { originalName: string; sizeBytes: number } | undefined
}

/**
 * `ui/consent.tsx`: what people of the site are asked about a text such as the terms. The
 * screens of whichever plugin has these texts show it, and store it once they have saved
 * the text itself.
 */
export interface PluginConsent {
  /** What to choose for a kind of text, in the dialog that names it. */
  KindField: ComponentType<{
    /** Left out for a new one. */
    id?: string
    onChange: (choice: string) => void
    /** What someone has chosen. Nothing until then. */
    value?: string
  }>
  /** Whether a version asks everyone again. Nothing where it makes no difference. */
  VersionField: ComponentType<{
    asksAgain: boolean
    /** ID of the kind. */
    kind: string
    onChange?: (asksAgain: boolean) => void
  }>
  /** What to know before a version takes effect. Nothing if nobody has to agree. */
  VersionWarning: ComponentType<{
    asksAgain: boolean
    /** Once it is saved, not on a day to come. */
    atOnce: boolean
    /** Whether there is none before it. */
    first: boolean
    /** ID of the kind. */
    kind: string
  }>
  /** What a new kind begins with. */
  begin: string
  /** Whether a version asks everyone again, by its ID. */
  readVersion: (id: string) => Promise<boolean>
  /** What another name of a kind does not change. */
  renameNote: Record<Locale, string>
  saveKind: (id: string, choice: string) => Promise<void>
  /** Only before the version takes effect. */
  saveVersion: (id: string, asksAgain: boolean) => Promise<void>
}

export interface ImagePickerProps {
  onClose: () => void
  /** Leaves out the description, for screens that ask for it themselves. */
  onlyImage?: boolean
  onPick: (image: { alt: string; src: string }) => void
  /** Start with the description of the library, for the default language. */
  suggestAlt: boolean
}

/** `ui/member.tsx`: what a plugin has of a member, on the page about them. */
export interface PluginMember {
  /** At the end of the page. Nothing if there is nothing to show. */
  Card: ComponentType<{ memberId: string }>
  /** What does not go together with the membership, in a sentence. */
  stays: Record<Locale, string>
}

/** `ui/account.tsx`: what a plugin has to do with an administrator. */
export interface PluginAccount {
  /** What happens to it when the account is deleted. Nothing if nothing does. */
  DeleteNote: ComponentType<{ username: string }>
}
