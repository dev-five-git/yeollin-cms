import type { PluginActivity } from '@/lib/plugin-parts'

export const activity: PluginActivity = {
  settings: (locale) =>
    locale === 'ko'
      ? {
          defaultLocale: { label: '기본 언어' },
          languages: { label: '언어' },
          name: { label: '사이트 이름' },
          timeZone: { label: '시간대' },
        }
      : {
          defaultLocale: { label: 'Default language' },
          languages: { label: 'Languages' },
          name: { label: 'Site name' },
          timeZone: { label: 'Time zone' },
        },
  // The title of the plugin already says that these are settings.
  settingsOf: { en: 'Site', ko: '사이트' },
}
