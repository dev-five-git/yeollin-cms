import type { PluginActivity } from '@/lib/plugin-parts'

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

const string = (value: unknown) => (typeof value === 'string' ? value : '')

export const activity: PluginActivity = {
  describe: ({ name, payload }, { file, locale, on }) => {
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
      case 'forms.changed':
        return on(text.form, string(payload.name), [
          payload.enabled ? text.open : text.closed,
        ])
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
