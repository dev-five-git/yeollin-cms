import type { Locale } from '@/lib/locale'
import type { PluginActivity, SettingChange } from '@/lib/plugin-parts'

import {
  type LoginKind,
  memberAddress,
  type MemberStatus,
  type Service,
} from './api'
import { membersText } from './members-text'
import { settingsText } from './settings-text'

const TEXT = {
  en: {
    again: {
      label: 'Ask again after this version',
      off: 'No',
      on: 'Yes',
    },
    asks: {
      nothing: 'Only told',
      optional: 'Can refuse',
      required: 'Has to agree',
    } as Record<string, string>,
    asksLabel: 'Consent of members',
    byMember: 'Member',
    document: 'Consent of members',
    ended: 'membership ended',
    kind: 'Kind of member',
    left: 'left',
    lifted: 'Restriction lifted',
    member: 'Member',
    onlyThen:
      'When members leave by themselves, it is only recorded if a service did not end the connection.',
    open: 'Open the member',
    order: 'Order',
    people: (count: number) =>
      `${count.toLocaleString()} ${count === 1 ? 'member' : 'members'}`,
    restricted: (day?: string) =>
      day ? `Restricted until ${day}` : 'Restricted without an end',
    returning: (count: number) => `${count} had left while being restricted`,
    secret: 'Secret',
    service: 'Other service',
    stillConnected: 'Still connected',
  },
  ko: {
    again: {
      label: '다시 동의 받기',
      off: '사용 안 함',
      on: '사용',
    },
    asks: {
      nothing: '알리기만 함',
      optional: '선택 동의',
      required: '필수 동의',
    } as Record<string, string>,
    asksLabel: '회원 동의',
    byMember: '회원 본인',
    document: '회원 동의',
    ended: '탈퇴 처리',
    kind: '회원 유형',
    left: '탈퇴',
    lifted: '이용 제한 해제',
    member: '회원',
    onlyThen:
      '회원이 직접 탈퇴한 일은 업체 연결을 끊지 못했을 때만 기록합니다.',
    open: '회원 상세 보기',
    order: '순서',
    people: (count: number) => `${count.toLocaleString()}명`,
    restricted: (day?: string) =>
      day ? `이용 제한: ${day}까지` : '이용 제한: 무기한',
    returning: (count: number) => `이용 제한 중에 탈퇴했던 회원 ${count}명`,
    secret: '비밀 키',
    service: '간편 가입',
    stillConnected: '끊지 못한 연결',
  },
}

const string = (value: unknown) => (typeof value === 'string' ? value : '')
/** The beginning is enough to tell members apart, whose names nobody keeps. */
const shortId = (id: unknown) => string(id).slice(0, 8)

const servicesIn = (value: unknown, locale: Locale) =>
  ((value ?? []) as Service[]).map(
    (service) => membersText(locale).services[service],
  )

export const activity: PluginActivity = {
  describe: ({ name, payload }, { configured, file, locale, on }) => {
    const text = TEXT[locale]
    const words = membersText(locale)
    const id = string(payload.memberId)
    const open = { href: memberAddress(id), label: text.open }
    const member = (notes: string[], more?: string) => ({
      ...on(
        text.member,
        [shortId(id), more].filter(Boolean).join(' · '),
        notes,
      ),
      open,
    })
    const changes = (payload.changes ?? []) as SettingChange[]
    const title = string(payload.name)
    const connected = servicesIn(payload.stillConnected, locale).join(', ')
    const more = connected
      ? [{ label: text.stillConnected, value: connected }]
      : []

    switch (name) {
      case 'members.document_changed':
        return configured(text.document, title, changes)
      case 'members.ended':
        return { ...member([string(payload.reason)], text.ended), more }
      case 'members.exported': {
        const status = payload.status as MemberStatus | null
        const login = payload.login as LoginKind | null
        return file(on('', text.member), {
          conditions: [
            status ? words.statuses[status] : '',
            login ? words.logins[login] : '',
            string(payload.kind),
          ].filter(Boolean),
          count: text.people,
        })
      }
      case 'members.kind_changed':
        return { ...configured(text.member, shortId(id), changes), open }
      case 'members.kind_created':
      case 'members.kind_deleted':
        return on(text.kind, title)
      case 'members.kind_revised':
        return configured(text.kind, title, changes)
      case 'members.registered': {
        const returning = Number(payload.returning ?? 0)
        const target = `${text.member} ${text.people(Number(payload.count ?? 0))}`
        return on('', target, returning > 0 ? [text.returning(returning)] : [])
      }
      case 'members.restricted':
        return member([text.restricted(string(payload.until) || undefined)])
      case 'members.restriction_lifted':
        return member([text.lifted])
      case 'members.service_saved':
        return configured(
          text.service,
          words.services[payload.service as Service] ?? '',
          changes,
        )
      case 'members.still_connected':
        return {
          ...member([], text.left),
          by: text.byMember,
          hint: text.onlyThen,
          more,
          short: `${text.stillConnected}: ${connected}`,
        }
      case 'members.viewed':
        return member([])
    }
  },
  settings: (locale) => {
    const text = TEXT[locale]
    const words = settingsText(locale)
    return {
      asks: {
        label: text.asksLabel,
        words: (value) => text.asks[string(value)] ?? '',
      },
      asksAgain: { label: text.again.label, switch: text.again },
      clientId: { label: words.services.columns.clientId },
      isDefault: {
        label: words.kinds.columns.isDefault,
        switch: { off: words.off, on: words.on },
      },
      keyId: { label: words.apple.keyId.label },
      kind: { label: text.kind },
      maskList: {
        label: words.list.mask.label,
        switch: { off: words.off, on: words.on },
      },
      name: { label: words.addKind.name },
      origin: { label: words.services.callback },
      passwordSignUp: {
        label: words.password.label,
        switch: { off: words.off, on: words.on },
      },
      place: { label: text.order },
      resetUrl: { label: words.reset.label },
      returnUrls: {
        label: words.returnUrls.title,
        words: (value) => ((value ?? []) as string[]).join(', ') || '-',
      },
      secret: { label: text.secret },
      services: {
        label: words.services.title,
        words: (value) => servicesIn(value, locale).join(', ') || '-',
      },
      teamId: { label: words.apple.teamId.label },
      usernames: {
        label: words.usernames.label,
        words: (value) =>
          value === 'email' ? words.usernames.email : words.usernames.chosen,
      },
    }
  },
}
