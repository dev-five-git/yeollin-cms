import { exportText } from '@/components/common/export-text'
import {
  describeContent,
  entryWordsOf,
  isOfContent,
} from '@/lib/content-activity'
import { goneAccount } from '@/lib/content-edit'
import { timeAt } from '@/lib/days'
import type { ExportReason } from '@/lib/export-reason'
import type { Locale } from '@/lib/locale'
import type {
  ActivityTools,
  Described,
  People,
  SettingChange,
  SettingNote,
  SettingWords,
} from '@/lib/plugin-parts'
import { type Plugin, titleOf } from '@/lib/plugins'
import { parts } from '@/plugin-parts/activity'

import { activityText } from './activity-text'
import type { AuditRecord } from './api'

const TEXT = {
  en: {
    another: 'changed',
    count: (count: number) => `${count.toLocaleString()} records`,
    off: 'off',
    on: 'on',
    settingsOf: (name: string) => `${name} settings`,
  },
  ko: {
    another: '바꿈',
    count: (count: number) => `${count.toLocaleString()}건`,
    off: '끔',
    on: '켬',
    settingsOf: (name: string) => `${name} 설정`,
  },
}

/** Whether a plugin shows in the menu, which is a setting of every plugin. */
const MENU: Record<Locale, SettingWords> = {
  en: { label: 'Show in the menu', switch: { off: 'Off', on: 'On' } },
  ko: { label: '메뉴 표시', switch: { off: '사용 안 함', on: '사용' } },
}

const ENTRIES = entryWordsOf(parts)

const string = (value: unknown) => (typeof value === 'string' ? value : '')

/** Who and what the records are about. */
export interface DescribeContext {
  locale: Locale
  people: People
  plugins: Plugin[]
  timeZone: string
}

/** Someone with name and username, such as 김하늘 (kimsky). */
export const personWith = (
  username: string,
  people: People,
  locale: Locale,
) => {
  if (!username) return goneAccount(locale)
  return people[username] ? `${people[username]} (${username})` : username
}

/** Who did it, for one line. `by` is for those who are neither of the usual ones. */
export function whoDid(
  { actor, kind }: Pick<AuditRecord, 'actor'> & { kind?: string },
  people: People,
  locale: Locale,
  by?: string,
) {
  if (typeof actor === 'string') return personWith(actor, people, locale)
  const text = activityText(locale)
  return by ?? (kind === 'access' ? text.unknown : text.server)
}

/** Browser and system of a visit, if the request told. */
export const browserOf = ({ payload }: AuditRecord, locale: Locale) =>
  string(payload.browser) || activityText(locale).unknownBrowser

const on: ActivityTools['on'] = (
  kind,
  title,
  notes = [],
  short = notes.join(', '),
) => {
  const target = [kind, title].filter(Boolean).join(' · ')
  return { notes, short, subject: target, target }
}

/** Settings of something. Only one of them fits into the list as a whole. */
function configured(
  kind: string,
  title: string,
  changes: SettingChange[],
  words: (key: string) => SettingWords | undefined,
  locale: Locale,
): Described {
  const wordsOf = ({ key }: SettingChange) => words(key) ?? { label: key }
  const notes = changes
    .flatMap(
      (change) =>
        wordsOf(change).notes?.(change) ?? [
          settingNote(change, wordsOf(change), locale),
        ],
    )
    // Several parts of a setting may have the same words.
    .filter(
      ({ label, value }, index, all) =>
        all.findIndex(
          (note) => note.label === label && note.value === value,
        ) === index,
    )
  const [only] = notes
  return on(
    kind,
    title,
    notes.map(({ label, value }) => (value ? `${label}: ${value}` : label)),
    notes.length === 1
      ? [wordsOf(changes[0]).unnamed ? '' : only.label, only.value]
          .filter(Boolean)
          .join(' ')
      : [...new Set(changes.map((change) => wordsOf(change).label))].join(', '),
  )
}

/** Old and new value of a setting, unless it has none that fits into a line. */
function settingNote(
  { after, before }: SettingChange,
  { label, switch: names, unit = '', words }: SettingWords,
  locale: Locale,
): SettingNote {
  const text = TEXT[locale]
  // Nobody may read these, so they only tell that there is another one.
  if (before === null && after === null) return { label, value: text.another }
  const { off, on } = names ?? text
  const told = (setting: unknown) => {
    if (typeof setting === 'boolean') return setting ? on : off
    if (typeof setting === 'number') return `${setting}${unit}`
    if (typeof setting === 'string' && !setting) return '-'
    return words?.(setting) || (typeof setting === 'string' ? setting : '')
  }
  const [old, now] = [told(before), told(after)]
  if (!old || !now || old === now) {
    return { label, value: before === undefined ? now : '' }
  }
  return { label, value: `${old} → ${now}` }
}

/** An event in words. The plugin it comes from knows them, if it is installed. */
export function describe(
  record: AuditRecord,
  { locale, people, plugins, timeZone }: DescribeContext,
): Described {
  const { name, payload } = record
  const text = TEXT[locale]
  const own = name.split('.')[0]
  const wordsOf = (plugin: string) => {
    const words = parts[plugin]?.settings?.(locale) ?? {}
    return (key: string) =>
      words[key] ?? parts[plugin]?.settingIn?.(key, locale)
  }

  if (name === 'settings.changed') {
    const plugin = string(payload.plugin)
    const known = plugins.find((entry) => entry.name === plugin)
    const title =
      parts[plugin]?.settingsOf?.[locale] ?? (known && titleOf(known, locale))
    return configured(
      title ? text.settingsOf(title) : settingsIn(record, locale),
      '',
      (payload.changes ?? []) as SettingChange[],
      (key) => wordsOf(plugin)(key) ?? { menu: MENU[locale] }[key],
      locale,
    )
  }
  const tools: ActivityTools = {
    configured: (kind, title, changes) =>
      configured(kind, title, changes, wordsOf(own), locale),
    file: (described, words) => file(described, record, locale, words),
    locale,
    on,
    person: (username) => personWith(string(username), people, locale),
    plugins,
    time: (moment) => timeAt(moment, timeZone),
  }
  if (isOfContent(name)) return describeContent(record, tools, ENTRIES)
  return parts[own]?.describe?.(record, tools) ?? untold(record, locale)
}

/**
 * An event whose plugin is not part of the build any more. What it was about is on
 * record, and so is whose data was in a file.
 */
function untold(record: AuditRecord, locale: Locale): Described {
  const described = on('', record.subject || record.name)
  return record.payload.reason ? file(described, record, locale) : described
}

/** What the settings were of, from the names that a search would find. */
function settingsIn({ payload, subject }: AuditRecord, locale: Locale) {
  const names = (subject ?? '').split(' · ')
  return (
    (locale === 'ko'
      ? names.findLast((name) => name.endsWith(' 설정'))
      : names.find((name) => name.endsWith(' settings'))) ??
    TEXT[locale].settingsOf(string(payload.plugin))
  )
}

/** Adds why someone made a file, and of what. */
function file(
  described: Described,
  { payload }: AuditRecord,
  locale: Locale,
  {
    conditions = [],
    count: counted,
  }: NonNullable<Parameters<ActivityTools['file']>[1]> = {
    count: TEXT[locale].count,
  },
): Described {
  const { reasons } = exportText(locale)
  const text = activityText(locale)
  const count = Number(payload.count ?? 0)
  const period = [string(payload.from), string(payload.to)].filter(Boolean)
  const numbers = string(payload.numbers)
  const why = [
    reasons[payload.reason as ExportReason],
    string(payload.reasonDetail),
  ]
    .filter(Boolean)
    .join(' · ')
  return {
    ...described,
    conditions: [
      ...conditions,
      period.length > 0 ? period.join(' ~ ') : text.allTime,
      ...(payload.searched ? [text.searched] : []),
    ].join(' · '),
    notes: [why],
    short: why,
    numbers: numbers
      ? { count, list: numbers.replace(/(\d+)/g, '#$1').replaceAll('-', '~') }
      : undefined,
    target: `${described.target} ${counted(count)}`,
  }
}
