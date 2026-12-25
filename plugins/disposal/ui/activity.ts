import type { Locale } from '@/lib/locale'
import type { PluginActivity } from '@/lib/plugin-parts'
import { retentionName } from '@/lib/retention'

import type { EraseReason } from './api'
import { disposalText } from './disposal-text'

const TEXT = {
  en: { atOnce: 'At once', months: 'Retention period' },
  ko: { atOnce: '바로 파기', months: '보관 기간' },
}

const string = (value: unknown) => (typeof value === 'string' ? value : '')

export const activity: PluginActivity = {
  describe: ({ name, payload }, { configured, locale, on }) => {
    const text = disposalText(locale)
    // The words are of then, as the plugin with the data may be gone by now.
    const titles = payload.title as Record<Locale, string> | undefined
    const title = titles?.[locale] ?? string(payload.kind)
    if (name === 'disposal.period_changed') {
      // As texts, since a number would stand there without its unit.
      const nameOf = (months: unknown) => {
        if (months === 0) return TEXT[locale].atOnce
        return retentionName(typeof months === 'number' ? months : null, locale)
      }
      return configured(text.title, title, [
        {
          after: nameOf(payload.after),
          before: nameOf(payload.before),
          key: 'months',
        },
      ])
    }
    if (name !== 'disposal.erased') return undefined
    const reason = text.reasons[payload.reason as EraseReason]
    const detail = string(payload.detail)
    return on(title, text.history.itemsOf(Number(payload.items ?? 0)), [
      detail ? `${reason}: ${detail}` : reason,
    ])
  },
  settings: (locale) => ({ months: { label: TEXT[locale].months } }),
}
