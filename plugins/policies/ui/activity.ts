import type { PluginActivity, SettingChange } from '@/lib/plugin-parts'

import { policiesText } from './policies-text'

const POLICY = { en: 'Policy', ko: '약관·방침' }
const KIND = { en: 'Kind of policy', ko: '약관 종류' }

const string = (value: unknown) => (typeof value === 'string' ? value : '')

export const activity: PluginActivity = {
  describe: ({ name, payload }, { configured, locale, on }) => {
    const title = string(payload.name)
    const changes = (payload.changes ?? []) as SettingChange[]
    switch (name) {
      case 'policies.kind_changed':
        return configured(KIND[locale], title, changes)
      case 'policies.kind_created':
      case 'policies.kind_deleted':
      case 'policies.kind_restored':
        return on(KIND[locale], title, [])
      case 'policies.version_dated':
        return configured(POLICY[locale], title, changes)
    }
  },
  entries: { policies: { name: POLICY } },
  settings: (locale) => {
    const text = policiesText(locale)
    return {
      effectiveOn: {
        label: text.effective.label,
        words: (value) => (value === null ? '-' : string(value)),
      },
      names: {
        label: text.kind.name,
        words: (value) =>
          Object.values((value ?? {}) as Record<string, string>).join(' / '),
      },
      slug: { label: text.kind.slug },
    }
  },
}
