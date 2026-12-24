import { nativeName } from './content-edit'
import type { Locale } from './locale'
import type {
  ActivityRecord,
  ActivityTools,
  Described,
  EntryWords,
  WebhookEvent,
} from './plugin-parts'
import { collectionTitle } from './plugins'

const TEXT = {
  en: {
    added: 'Old address added',
    planned: (time: string) => `for ${time}`,
    removed: 'Old address removed',
    translation: (language: string) => `${language} translation`,
  },
  ko: {
    added: '옛 주소 추가',
    planned: (time: string) => `${time} 예약`,
    removed: '옛 주소 삭제',
    translation: (language: string) => `${language} 번역`,
  },
}

const string = (value: unknown) => (typeof value === 'string' ? value : '')

/** Whether the event is one that the content of every plugin has. */
export const isOfContent = (event: string) => event.startsWith('content.')

/** When something appears, if that was still to come. */
export const plannedNotes = (
  publishedAt: string,
  createdAt: string | undefined,
  { locale, time }: Pick<ActivityTools, 'locale' | 'time'>,
) =>
  createdAt && publishedAt && Date.parse(publishedAt) > Date.parse(createdAt)
    ? [TEXT[locale].planned(time(publishedAt))]
    : []

/** Which translation it was, if any. */
export const languageNotes = (code: string, locale: Locale) =>
  code ? [TEXT[locale].translation(nativeName(code))] : []

/** An event of content in words, whichever plugin it belongs to. */
export function describeContent(
  { createdAt, payload }: ActivityRecord,
  { locale, on, plugins, time }: ActivityTools,
  words: Record<string, EntryWords | undefined>,
): Described {
  const text = TEXT[locale]
  const entry: Record<string, unknown> = {
    ...payload,
    ...(payload.content as object | undefined),
  }
  const changed = (label: string, slugs: unknown) =>
    Array.isArray(slugs) && slugs.length > 0
      ? [`${label} ${slugs.join(', ')}`]
      : []
  const collection = string(entry.collection)
  return on(
    words[collection]?.name[locale] ??
      collectionTitle(plugins, collection, locale),
    string(entry.title),
    [
      ...(words[collection]?.notes?.(entry) ?? []),
      ...plannedNotes(string(entry.publishedAt), createdAt, { locale, time }),
      ...languageNotes(string(payload.locale), locale),
      ...changed(text.added, entry.added),
      ...changed(text.removed, entry.removed),
    ],
  )
}

/** What webhooks can tell about the content of every plugin. */
export const CONTENT_WEBHOOK_EVENTS: WebhookEvent[] = [
  {
    name: 'content.published',
    short: { en: 'Content published', ko: '콘텐츠 게시' },
    when: { en: 'Content is published', ko: '콘텐츠를 게시했을 때' },
  },
  {
    name: 'content.unpublished',
    short: { en: 'Content unpublished', ko: '콘텐츠 게시 내림' },
    when: { en: 'Content is unpublished', ko: '콘텐츠 게시를 내렸을 때' },
  },
  {
    name: 'content.updated',
    short: { en: 'Content changed', ko: '콘텐츠 수정' },
    when: {
      en: 'Published content changes',
      ko: '게시 중인 콘텐츠를 수정했을 때',
    },
  },
  {
    name: 'content.deleted',
    short: { en: 'Content deleted', ko: '콘텐츠 삭제' },
    when: {
      en: 'Published content is deleted',
      ko: '게시 중인 콘텐츠를 삭제했을 때',
    },
  },
]

/** Of the content of the build, such as `pages`. */
export const entryWordsOf = (
  parts: Record<string, { entries?: Record<string, EntryWords> }>,
): Record<string, EntryWords | undefined> =>
  Object.assign({}, ...Object.values(parts).map(({ entries }) => entries))
