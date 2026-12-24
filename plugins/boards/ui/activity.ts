import type { Locale } from '@/lib/locale'
import type {
  PluginActivity,
  SettingChange,
  SettingWords,
} from '@/lib/plugin-parts'

import { boardsText } from './boards-text'

const BOARD = { en: 'Board', ko: '게시판' }

/** How many went with a board. */
const postsIn = (count: number, locale: Locale) =>
  locale === 'ko'
    ? `글 ${count}건`
    : `${count} ${count === 1 ? 'post' : 'posts'}`

const string = (value: unknown) => (typeof value === 'string' ? value : '')

/** Names by language, or a list of them, in one line. */
const namesIn = (value: unknown): string =>
  Array.isArray(value)
    ? value.map((names) => namesIn(names)).join(', ')
    : Object.values((value ?? {}) as Record<string, string>).join(' / ')

/** Where a post is, from what the public API finds it by. */
const placeOf = ({ own }: Record<string, unknown>) => {
  const { address } = (own ?? {}) as { address?: Record<string, unknown> }
  return address?.board ? [`/${string(address.board)}`] : []
}

export const activity: PluginActivity = {
  describe: ({ name, payload }, { configured, locale, on }) => {
    const board = string(payload.name)
    switch (name) {
      case 'boards.changed':
        return configured(
          BOARD[locale],
          board,
          (payload.changes ?? []) as SettingChange[],
        )
      case 'boards.created':
      case 'boards.deleted':
      case 'boards.restored':
        return on(BOARD[locale], board, [
          `/${string(payload.slug)}`,
          ...(payload.posts ? [postsIn(Number(payload.posts), locale)] : []),
        ])
    }
  },
  entries: {
    posts: { name: { en: 'Post', ko: '게시판 글' }, notes: placeOf },
  },
  settings: (locale) => {
    const text = boardsText(locale)
    const { categories, writing } = text
    const none = { en: 'None', ko: '없음' }[locale]
    const used = (label: string): SettingWords => ({
      label,
      switch: { off: text.off, on: text.on },
    })
    const list = (value: unknown) =>
      Array.isArray(value) && value.length > 0
        ? value.map((slug) => `/${slug}`).join(', ')
        : none
    return {
      approvalEnabled: used(writing.approval),
      attachmentMaxMb: { label: writing.megabytesOf, unit: 'MB' },
      attachmentsEnabled: used(writing.attachments),
      categories: {
        label: { en: 'List of categories', ko: '분류 목록' }[locale],
        words: (value) => namesIn(value) || none,
      },
      categoriesEnabled: used(categories.label),
      inMenu: used(text.inMenu),
      names: { label: categories.name, words: namesIn },
      oldSlugs: { label: text.oldAddresses.title, words: list },
      periodsEnabled: used(writing.periods),
      pinningEnabled: used(writing.pinning),
      position: { label: categories.order },
      public: {
        label: text.visibility.label,
        switch: { off: text.private, on: text.public },
        unnamed: true,
      },
      slug: {
        label: text.address.label,
        words: (value) => `/${string(value)}`,
      },
    }
  },
}
