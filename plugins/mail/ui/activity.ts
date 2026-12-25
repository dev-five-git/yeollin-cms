import { nativeName } from '@/lib/content-edit'
import type { Locale } from '@/lib/locale'
import type { PluginActivity, SettingChange } from '@/lib/plugin-parts'

import type { Reason, Security } from './api'
import { historyText } from './history-text'
import { settingsText } from './settings-text'

const TEXT = {
  en: {
    again: 'Sent again',
    failed: (reason: string) => `Not sent: ${reason}`,
    mail: 'Mail',
    settings: 'Mail settings',
    template: 'Mail template',
    test: 'Test mail',
  },
  ko: {
    again: '다시 보냄',
    failed: (reason: string) => `보내지 못함: ${reason}`,
    mail: '메일',
    settings: '메일 설정',
    template: '메일 템플릿',
    test: '테스트 메일',
  },
}

const string = (value: unknown) => (typeof value === 'string' ? value : '')

/** What a kind of mail is called, if the event tells. */
const titleOf = (value: unknown, locale: Locale) => {
  const title = value as null | Record<Locale, string> | undefined
  return title ? [title[locale]] : []
}

export const activity: PluginActivity = {
  actions: ['sent'],
  describe: ({ name, payload }, { configured, locale, on }) => {
    const text = TEXT[locale]
    switch (name) {
      case 'mail.sent_again':
        return on(text.mail, string(payload.recipient), [
          ...titleOf(payload.title, locale),
          text.again,
        ])
      case 'mail.settings_changed':
        return configured(
          text.settings,
          '',
          (payload.changes ?? []) as SettingChange[],
        )
      case 'mail.template_changed':
        return on(text.template, titleOf(payload.title, locale).join(''), [
          nativeName(string(payload.locale)),
        ])
      case 'mail.tested': {
        const reason = payload.reason as null | Reason | undefined
        return on(text.test, string(payload.recipient), [
          ...titleOf(payload.title, locale),
          ...(reason ? [text.failed(historyText(locale).reasons[reason])] : []),
        ])
      }
    }
  },
  settings: (locale) => {
    const { fields, security } = settingsText(locale)
    return {
      adminUrl: { label: fields.adminUrl.label },
      fromAddress: { label: fields.fromAddress.label },
      fromName: { label: fields.fromName.label },
      host: { label: fields.host.label },
      password: { label: fields.password.label },
      port: { label: fields.port.label },
      replyTo: { label: fields.replyTo.label },
      security: {
        label: fields.security.label,
        words: (value) => security[value as Security] ?? String(value ?? ''),
      },
      username: { label: fields.username.label },
    }
  },
}
