import type { ActivityTools, PluginActivity } from '@/lib/plugin-parts'

import type { FormPeriod } from './api'
import { formText } from './form-text'
import { hasSitePeriod, periodName } from './period-name'

const TEXT = {
  en: {
    closed: 'Closed',
    file: 'attached file',
    form: 'Form',
    open: 'Open',
    response: 'Response',
  },
  ko: {
    closed: '닫힘',
    file: '첨부 파일',
    form: '폼',
    open: '받는 중',
    response: '폼 응답',
  },
}

interface PeriodChange {
  after: FormPeriod
  before: FormPeriod
  /** Of the site, when someone changed it. */
  siteMonths?: number | null
}

/** Such as 응답 보관 기간 3개월 → 1년. */
function periodNote(
  { after, before, siteMonths }: PeriodChange,
  { locale, plugins }: Pick<ActivityTools, 'locale' | 'plugins'>,
) {
  const { label } = formText(locale).period
  const followsSite = hasSitePeriod(plugins, siteMonths)
  const nameOf = (period: FormPeriod) => periodName(period, followsSite, locale)
  return `${label} ${nameOf(before)} → ${nameOf(after)}`
}

const string = (value: unknown) => (typeof value === 'string' ? value : '')

export const activity: PluginActivity = {
  describe: ({ name, payload }, { file, locale, on, plugins }) => {
    const text = TEXT[locale]
    const numbered = `${string(payload.formName)} #${payload.number}`
    switch (name) {
      case 'forms.file-downloaded':
        return on(text.response, `${numbered} · ${text.file}`)
      case 'forms.submission-deleted':
      case 'forms.submission-viewed':
        return on(text.response, numbered)
      case 'forms.submissions-exported':
        return file(on(text.response, string(payload.formName)))
      case 'forms.changed': {
        const state = payload.enabled ? text.open : text.closed
        const period = payload.period as PeriodChange | undefined
        if (!period) return on(text.form, string(payload.name), [state])
        const note = periodNote(period, { locale, plugins })
        // The list has no room for both.
        return on(text.form, string(payload.name), [note, state], note)
      }
      case 'forms.deleted':
        return on(text.form, string(payload.name))
    }
  },
  webhookEvents: [
    {
      name: 'forms.submitted',
      note: {
        en: 'Of a form response, only the name of the form and the number are sent.',
        ko: '폼 응답은 폼 이름과 응답 번호만 보냅니다.',
      },
      short: { en: 'Form sent', ko: '폼 제출' },
      when: { en: 'A form response comes in', ko: '폼 응답이 들어왔을 때' },
    },
  ],
}
