import type { PluginActivity } from '@/lib/plugin-parts'

const REDIRECT = { en: 'Redirect', ko: '리다이렉트' }

const string = (value: unknown) => (typeof value === 'string' ? value : '')

export const activity: PluginActivity = {
  describe: ({ name, payload }, { locale, on }) => {
    switch (name) {
      case 'redirects.changed':
        return on(
          REDIRECT[locale],
          string(payload.sourcePath),
          // An arrow would read as if this was changed to that.
          [string(payload.destinationPath)],
        )
      case 'redirects.deleted':
        return on(REDIRECT[locale], string(payload.sourcePath))
    }
  },
}
