import { nativeName } from '@/lib/content-edit'
import type { Locale } from '@/lib/locale'
import type { PluginActivity } from '@/lib/plugin-parts'
import { collectionTitle } from '@/lib/plugins'

const TEXT = {
  en: {
    added: 'Old address added',
    removed: 'Old address removed',
    translation: (language: string) => `${language} translation`,
  },
  ko: {
    added: '옛 주소 추가',
    removed: '옛 주소 삭제',
    translation: (language: string) => `${language} 번역`,
  },
}

/** One entry of the collections that this plugin brings itself. */
const ENTRIES: Record<string, Record<Locale, string>> = {
  pages: { en: 'Page', ko: '페이지' },
}

const string = (value: unknown) => (typeof value === 'string' ? value : '')

export const activity: PluginActivity = {
  describe: ({ payload }, { locale, on, plugins }) => {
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
      ENTRIES[collection]?.[locale] ??
        collectionTitle(plugins, collection, locale),
      string(entry.title),
      [
        ...(string(payload.locale)
          ? [text.translation(nativeName(string(payload.locale)))]
          : []),
        ...changed(text.added, entry.added),
        ...changed(text.removed, entry.removed),
      ],
    )
  },
  webhookEvents: [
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
  ],
}
