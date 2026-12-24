import type { PluginActivity } from '@/lib/plugin-parts'

export const activity: PluginActivity = {
  settings: (locale) =>
    locale === 'ko'
      ? {
          adminName: { label: '관리자 이름' },
          defaultLocale: { label: '기본 언어' },
          languages: { label: '언어' },
          logoDark: { label: '어두운 배경용 로고' },
          logoLight: { label: '밝은 배경용 로고' },
          name: { label: '사이트 이름' },
          timeZone: { label: '시간대' },
        }
      : {
          adminName: { label: 'Name of the admin' },
          defaultLocale: { label: 'Default language' },
          languages: { label: 'Languages' },
          logoDark: { label: 'Logo for dark backgrounds' },
          logoLight: { label: 'Logo for light backgrounds' },
          name: { label: 'Site name' },
          timeZone: { label: 'Time zone' },
        },
  // The title of the plugin already says that these are settings.
  settingsOf: { en: 'Site', ko: '사이트' },
}
