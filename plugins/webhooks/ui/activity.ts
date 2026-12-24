import type { Locale } from '@/lib/locale'
import type { PluginActivity, SettingChange } from '@/lib/plugin-parts'
import { parts } from '@/plugin-parts/activity'

const string = (value: unknown) => (typeof value === 'string' ? value : '')

/** Short name of an event, if a plugin of the build has it. */
export const eventName = (event: string, locale: Locale) =>
  Object.values(parts).find((part) => part.webhookEvents?.[event])
    ?.webhookEvents?.[event][locale]

const eventNames = (locale: Locale) => (events: unknown) =>
  Array.isArray(events)
    ? events
        .map((event) => eventName(String(event), locale) ?? event)
        .join(', ')
    : ''

export const activity: PluginActivity = {
  describe: ({ name, payload }, { configured, locale, on }) => {
    const webhooks = locale === 'ko' ? '웹훅' : 'Webhook'
    if (name === 'webhooks.updated') {
      return configured(
        webhooks,
        string(payload.name),
        (payload.changes ?? []) as SettingChange[],
      )
    }
    if (name !== 'webhooks.created' && name !== 'webhooks.deleted') {
      return undefined
    }
    const webhook = (payload.webhook ?? {}) as Record<string, unknown>
    const told = (key: string) =>
      configured(webhooks, string(webhook.name), [
        { after: webhook[key], before: undefined, key },
      ])
    const address = told('url')
    return on(
      webhooks,
      string(webhook.name),
      [...address.notes, ...told('eventNames').notes],
      name === 'webhooks.created' ? address.short : '',
    )
  },
  settings: (locale) =>
    locale === 'ko'
      ? {
          allowPrivateNetworks: { label: '내부망 주소 허용' },
          enabled: {
            label: '사용 여부',
            switch: { off: '사용 안 함', on: '사용' },
            // Whether it is used needs no name.
            unnamed: true,
          },
          eventNames: { label: '보낼 이벤트', words: eventNames(locale) },
          name: { label: '이름' },
          secret: { label: '서명 비밀값' },
          timeoutSeconds: { label: '제한 시간', unit: '초' },
          url: { label: '받는 주소' },
        }
      : {
          allowPrivateNetworks: { label: 'Internal addresses' },
          enabled: {
            label: 'Use',
            switch: { off: 'Not used', on: 'Used' },
            unnamed: true,
          },
          eventNames: { label: 'Events', words: eventNames(locale) },
          name: { label: 'Name' },
          secret: { label: 'Signing secret' },
          timeoutSeconds: { label: 'Time limit', unit: ' s' },
          url: { label: 'Address' },
        },
}
