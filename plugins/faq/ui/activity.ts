import type { PluginActivity, SettingChange } from '@/lib/plugin-parts'

import { faqText } from './faq-text'

const QUESTION = { en: 'Question', ko: '질문' }
const CATEGORY = { en: 'FAQ category', ko: 'FAQ 분류' }

const string = (value: unknown) => (typeof value === 'string' ? value : '')

export const activity: PluginActivity = {
  describe: ({ name, payload }, { configured, locale, on }) => {
    const title = string(payload.name)
    const changes = (payload.changes ?? []) as SettingChange[]
    const { categories } = faqText(locale)
    switch (name) {
      case 'faq.category_changed':
        return configured(CATEGORY[locale], title, changes)
      case 'faq.category_created':
        return on(CATEGORY[locale], title, [])
      case 'faq.category_deleted':
        return on(
          CATEGORY[locale],
          title,
          payload.questions
            ? [categories.questionsOf(Number(payload.questions))]
            : [],
        )
      case 'faq.moved':
        return configured(QUESTION[locale], title, changes)
    }
  },
  entries: { faq: { name: QUESTION } },
  settings: (locale) => {
    const text = faqText(locale)
    return {
      names: {
        label: text.categories.name,
        words: (value) =>
          Object.values((value ?? {}) as Record<string, string>).join(' / '),
      },
      place: { label: text.order.label },
    }
  },
}
