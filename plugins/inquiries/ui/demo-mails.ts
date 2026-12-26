import type { DemoMail, DemoSentMail } from '@/lib/plugin-parts'

import { inquiryAddress } from './api'
import type { DemoInquiry } from './demo-inquiries'

const SITE_NAME = {
  example: { en: 'Example site', ko: '예시 사이트' },
  key: 'site-name',
  name: { en: 'Site name', ko: '사이트 이름' },
  needed: false,
}
const LINK = 'https://cms.example.com/inquiries'

/** As `plugins/inquiries/src/mails.rs` has them. */
export const demoMails = (sent: () => DemoSentMail[]): DemoMail[] => [
  {
    first: {
      en: {
        body: '<p>There is a new inquiry.</p><p>Received at: {{received-at}}</p><p>You can read it here: {{inquiry-link}}</p>',
        title: '[{{site-name}}] There is a new inquiry',
      },
      ko: {
        body: '<p>새 문의가 들어왔습니다.</p><p>접수 시각: {{received-at}}</p><p>아래 주소에서 확인하세요. {{inquiry-link}}</p>',
        title: '[{{site-name}}] 새 문의가 들어왔습니다',
      },
    },
    id: 'inquiries-received',
    inDefaultLanguage: true,
    name: { en: 'New inquiry', ko: '문의 접수 알림' },
    note: {
      en: 'Goes to the addresses in the settings of inquiries when there is a new one. As they belong to administrators, it is always in the default language.',
      ko: '새 문의가 들어오면 문의 설정에서 정한 주소로 보냅니다. 받는 사람이 관리자라 늘 기본 언어로 나갑니다.',
    },
    values: [
      SITE_NAME,
      {
        example: { en: '2026-12-25 14:22', ko: '2026-12-25 14:22' },
        key: 'received-at',
        name: { en: 'Received at', ko: '접수 시각' },
        needed: false,
      },
      {
        example: { en: LINK, ko: LINK },
        key: 'inquiry-link',
        name: { en: 'Inquiry link', ko: '문의 링크' },
        needed: true,
      },
    ],
  },
  {
    againAt: {
      possible: {
        en: 'You can send it again from the inquiry',
        ko: '문의에서 다시 보낼 수 있습니다',
      },
      replaced: {
        en: 'The answer was sent again from the inquiry',
        ko: '문의에서 답변을 다시 보냈습니다',
      },
    },
    first: {
      en: {
        body: '<p>Hello {{name}},</p><p>{{answer}}</p><p>If you have more questions, please send us a new inquiry.</p>',
        title: '[{{site-name}}] Our answer to {{inquiry-title}}',
      },
      ko: {
        body: '<p>{{name}} 님, 안녕하세요.</p><p>{{answer}}</p><p>더 궁금한 점이 있으면 다시 문의해 주세요.</p>',
        title: '[{{site-name}}] {{inquiry-title}} 답변드립니다',
      },
    },
    id: 'inquiries-reply',
    name: { en: 'Answer to an inquiry', ko: '문의 답변' },
    note: {
      en: 'Goes to whoever asked, once you send an answer to the inquiry.',
      ko: '1:1 문의에 답변을 보내면 문의한 사람에게 갑니다.',
    },
    sent,
    values: [
      {
        example: { en: 'Sky Kim', ko: '김하늘' },
        key: 'name',
        name: { en: 'Name', ko: '이름' },
        needed: false,
      },
      {
        example: { en: 'Group visits', ko: '단체 관람 문의' },
        key: 'inquiry-title',
        name: { en: 'Inquiry title', ko: '문의 제목' },
        needed: false,
      },
      {
        example: {
          en: 'Groups of 20 or more can book two weeks ahead.',
          ko: '20명 이상은 2주 전까지 예약하실 수 있습니다.',
        },
        key: 'answer',
        name: { en: 'Answer', ko: '답변 내용' },
        needed: true,
      },
      SITE_NAME,
    ],
  },
]

interface Mail {
  createdAt: string
  id: string
  reply: string
}

/** The mails with the answers, for the history of mails. */
export function demoPost(
  inquiries: () => DemoInquiry[],
  /** Sends the same mail again. */
  again: (own: DemoInquiry, reply: string) => void,
) {
  const mails: Mail[] = inquiries().flatMap(({ answers }) =>
    answers.map(({ createdAt, id }) => ({
      createdAt,
      id: `mail-${id}`,
      reply: id,
    })),
  )
  return {
    /** Another mail with this answer. The one before it stays as it is. */
    add: (reply: string) =>
      mails.push({
        createdAt: new Date().toISOString(),
        id: `mail-${reply}-${mails.length}`,
        reply,
      }),
    /** Without those of inquiries that are gone. */
    sent: () =>
      inquiries().flatMap((own) =>
        own.answers.flatMap(({ failure, id, state }): DemoSentMail[] => {
          const all = mails.filter(({ reply }) => reply === id)
          return all.map((mail, index) => {
            const isLast = index === all.length - 1
            return {
              again: () => again(own, id),
              attempts: failure === 'noAnswer' ? 4 : 1,
              createdAt: mail.createdAt,
              id: mail.id,
              page: inquiryAddress(own.id),
              reason: isLast ? failure : null,
              recipient: own.email,
              status: isLast ? state : 'replaced',
            }
          })
        }),
      ),
  }
}
