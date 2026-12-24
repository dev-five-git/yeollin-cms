import type { PluginActivity } from '@/lib/plugin-parts'

export const activity: PluginActivity = {
  settings: (locale) =>
    locale === 'ko'
      ? { shortcuts: { label: '바로가기' }, widgets: { label: '위젯' } }
      : { shortcuts: { label: 'Shortcuts' }, widgets: { label: 'Widgets' } },
}
