import type { PluginActivity, SettingChange } from '@/lib/plugin-parts'

import { bannersText } from './banners-text'

const POSITION = { en: 'Banner position', ko: '배너 위치' }
const BANNER = { en: 'Banner', ko: '배너' }

const string = (value: unknown) => (typeof value === 'string' ? value : '')

/** Where a banner is, or went, from what the public API finds it by. */
const placeOf = ({ own }: Record<string, unknown>) => {
  const { address } = (own ?? {}) as { address?: Record<string, unknown> }
  const { position, previousPosition } = address ?? {}
  return position
    ? [[previousPosition, position].filter(Boolean).join(' → ')]
    : []
}

export const activity: PluginActivity = {
  describe: ({ name, payload }, { configured, locale, on }) => {
    const title = string(payload.name)
    const changes = (payload.changes ?? []) as SettingChange[]
    switch (name) {
      case 'banners.moved':
        return configured(
          BANNER[locale],
          title,
          changes.map((change) => ({ ...change, key: 'bannerPlace' })),
        )
      case 'banners.position_changed':
        return configured(POSITION[locale], title, changes)
      case 'banners.position_created':
      case 'banners.position_deleted':
        return on(POSITION[locale], title, [string(payload.slug)])
    }
  },
  entries: { banners: { name: BANNER, notes: placeOf } },
  settings: (locale) => {
    const text = bannersText(locale)
    return {
      bannerPlace: { label: text.order.label },
      name: { label: text.positions.name, words: string },
      place: { label: text.order.label },
    }
  },
}
