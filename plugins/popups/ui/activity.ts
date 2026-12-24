import type { PluginActivity, SettingChange } from '@/lib/plugin-parts'

import { popupsText } from './popups-text'

const POPUP = { en: 'Popup', ko: '팝업' }

export const activity: PluginActivity = {
  describe: ({ name, payload }, { configured, locale }) => {
    if (name !== 'popups.moved') return
    return configured(
      POPUP[locale],
      typeof payload.name === 'string' ? payload.name : '',
      (payload.changes ?? []) as SettingChange[],
    )
  },
  entries: { popups: { name: POPUP } },
  settings: (locale) => {
    const { display, order } = popupsText(locale)
    return {
      atOnce: {
        label: display.atOnce,
        words: (value) => display.count(Number(value)),
      },
      autoAdvance: { label: display.autoAdvance },
      place: { label: order.label },
      seconds: {
        label: display.interval,
        words: (value) => display.seconds(Number(value)),
      },
    }
  },
}
