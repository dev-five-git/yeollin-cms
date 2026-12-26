import type { PluginActivity, SettingChange } from '@/lib/plugin-parts'

import type { DownloadReason } from './api'
import { backupText } from './backup-text'

const string = (value: unknown) => (typeof value === 'string' ? value : '')

export const activity: PluginActivity = {
  describe: ({ name, payload }, { configured, locale, on, time }) => {
    const text = backupText(locale)
    if (name === 'backup.schedule_changed') {
      return configured(
        text.schedule.title,
        '',
        (payload.changes ?? []) as SettingChange[],
      )
    }
    const madeAt = string(payload.madeAt)
    if (!madeAt) return undefined
    const backup = locale === 'ko' ? '백업' : 'Backup'
    const reason = text.download.reasons[payload.reason as DownloadReason]
    const detail = string(payload.reasonDetail)
    return on(
      backup,
      time(madeAt),
      reason ? [detail ? `${reason}: ${detail}` : reason] : [],
    )
  },
  settings: (locale) => {
    const { count, daily, frequency, off } = backupText(locale).schedule
    return {
      automatic: { label: frequency, switch: { off, on: daily } },
      keep: { label: count, unit: locale === 'ko' ? '개' : '' },
    }
  },
}
