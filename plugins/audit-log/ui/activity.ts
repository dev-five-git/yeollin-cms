import type { PluginActivity } from '@/lib/plugin-parts'

import { activityText } from './activity-text'
import type { RecordKind } from './api'

export const activity: PluginActivity = {
  describe: ({ name, payload }, { file, locale, on }) => {
    if (name !== 'audit-log.exported') return undefined
    const { kinds, title } = activityText(locale)
    return file(on(title, kinds[payload.kind as RecordKind]))
  },
  settings: (locale) =>
    locale === 'ko'
      ? {
          accessYears: { label: '접속 기록, 개인정보 처리 기록', unit: '년' },
          changeYears: { label: '설정·계정 변경 기록', unit: '년' },
        }
      : {
          accessYears: { label: 'Visits and personal data', unit: ' y' },
          changeYears: { label: 'Settings and accounts', unit: ' y' },
        },
}
