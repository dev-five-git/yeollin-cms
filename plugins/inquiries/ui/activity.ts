import { nativeName } from '@/lib/content-edit'
import type { PluginActivity } from '@/lib/plugin-parts'

import { inquiryAddress } from './api'

const TEXT = {
  en: {
    again: 'Sent again',
    answer: 'Answer',
    assignee: 'Assignee',
    consents: 'Privacy consent',
    file: 'Attached file',
    inquiries: (count: number) =>
      `${count.toLocaleString()} ${count === 1 ? 'inquiry' : 'inquiries'}`,
    inquiry: 'Inquiry',
    nobody: 'Nobody',
    notify: 'Addresses to notify',
    oneMember: 'One member',
    open: 'Open the inquiry',
    state: 'State',
    states: {
      done: 'Done',
      received: 'Received',
      working: 'In progress',
    } as Record<string, string>,
    unassigned: 'Nobody',
  },
  ko: {
    again: '다시 보냄',
    answer: '답변',
    assignee: '담당자',
    consents: '개인정보 동의 문구',
    file: '첨부 파일',
    inquiries: (count: number) => `${count.toLocaleString()}건`,
    inquiry: '1:1 문의',
    nobody: '없음',
    notify: '알림 받을 주소',
    oneMember: '회원 한 명',
    open: '문의 상세 보기',
    state: '상태',
    states: {
      done: '완료',
      received: '접수',
      working: '처리 중',
    } as Record<string, string>,
    unassigned: '담당자 없음',
  },
}

const string = (value: unknown) => (typeof value === 'string' ? value : '')

/** Records only have the number: who asked and what is gone one day, and they stay longer. */
export const activity: PluginActivity = {
  describe: ({ name, payload }, { configured, file, locale, on, person }) => {
    const text = TEXT[locale]
    const number = `#${Number(payload.number ?? 0)}`
    /** An empty username is of an account that is long gone. */
    const who = (value: unknown) =>
      typeof value === 'string' ? person(value) : null
    const open = {
      href: inquiryAddress(String(payload.number)),
      label: text.open,
    }
    switch (name) {
      case 'inquiries.answered':
        return { ...on(text.inquiry, `${number} · ${text.answer}`), open }
      case 'inquiries.answered_again':
        return {
          ...on(text.inquiry, `${number} · ${text.answer}`, [text.again]),
          open,
        }
      case 'inquiries.assignee_changed':
        // As whoever did it, also after another name or without the account.
        return {
          ...configured(text.inquiry, number, [
            {
              after: who(payload.to),
              before: who(payload.from),
              key: 'assignee',
            },
          ]),
          open,
        }
      case 'inquiries.deleted':
        return on(text.inquiry, number)
      case 'inquiries.viewed':
        return { ...on(text.inquiry, number), open }
      case 'inquiries.exported':
        return file(on('', text.inquiry), {
          conditions: [
            text.states[string(payload.state)] ?? '',
            who(payload.assignee) ?? '',
            payload.unassigned ? text.unassigned : '',
            payload.memberId ? text.oneMember : '',
          ].filter(Boolean),
          count: text.inquiries,
        })
      case 'inquiries.file_downloaded':
        return { ...on(text.inquiry, `${number} · ${text.file}`), open }
      case 'inquiries.state_changed':
        return {
          ...configured(text.inquiry, number, [
            { after: payload.to, before: payload.from, key: 'state' },
          ]),
          open,
        }
    }
  },
  // The text itself is too long for a record, whichever part of it is another one.
  settingIn: (key, locale) => {
    const [part, language] = key.split('.')
    if (part !== 'consents') return
    const label = `${TEXT[locale].consents} (${nativeName(language)})`
    return { label, notes: () => [{ label, value: '' }] }
  },
  settings: (locale) => {
    const text = TEXT[locale]
    return {
      assignee: {
        label: text.assignee,
        words: (value) => string(value) || text.nobody,
      },
      notify: { label: text.notify },
      state: {
        label: text.state,
        words: (value) => text.states[string(value)] ?? string(value),
      },
    }
  },
  webhookEvents: [
    {
      name: 'inquiries.received',
      note: {
        en: 'Of an inquiry, only the number is sent.',
        ko: '1:1 문의는 문의 번호만 보냅니다.',
      },
      short: { en: 'Inquiry received', ko: '문의 접수' },
      when: { en: 'An inquiry comes in', ko: '1:1 문의가 들어왔을 때' },
    },
  ],
}
