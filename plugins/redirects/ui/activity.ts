import type { PluginActivity, SettingChange } from '@/lib/plugin-parts'

import { readable } from './address'

const REDIRECT = { en: 'Redirect', ko: '리다이렉트' }

/** Records of earlier versions have addresses as someone had typed them. */
const shown = (value: unknown) =>
  typeof value === 'string' ? readable(value) : value

const string = (value: unknown) => (typeof value === 'string' ? value : '')

export const activity: PluginActivity = {
  describe: ({ name, payload }, { configured, locale, on }) => {
    const source = string(shown(payload.sourcePath))
    // An arrow would read as if this was changed to that.
    const destination = [string(shown(payload.destinationPath))].filter(Boolean)
    switch (name) {
      case 'redirects.changed':
        // Earlier versions only kept what it was like afterwards.
        return Array.isArray(payload.changes)
          ? configured(
              REDIRECT[locale],
              source,
              (payload.changes as SettingChange[]).map((change) => ({
                ...change,
                after: shown(change.after),
                before: shown(change.before),
              })),
            )
          : on(REDIRECT[locale], source, destination)
      case 'redirects.created':
      case 'redirects.deleted':
        return on(REDIRECT[locale], source, destination)
    }
  },
  settings: (locale) =>
    locale === 'ko'
      ? {
          destinationPath: { label: '새 주소' },
          enabled: {
            label: '사용 여부',
            switch: { off: '사용 안 함', on: '사용' },
            // Whether it is used needs no name.
            unnamed: true,
          },
          sourcePath: { label: '옛 주소' },
        }
      : {
          destinationPath: { label: 'New address' },
          enabled: {
            label: 'Use',
            switch: { off: 'Not used', on: 'Used' },
            unnamed: true,
          },
          sourcePath: { label: 'Old address' },
        },
}
