import { eraseDay } from '@/lib/days'
import { DAY, DEMO_USER } from '@/lib/demo'

import type {
  MemberConsent,
  MemberNote,
  MemberRestriction,
  Service,
} from './api'

/** A member as the server keeps it. */
export interface DemoMember {
  ageCheckedAt: string | null
  consents: (Omit<MemberConsent, 'names'> & { document: string })[]
  email: string | null
  eraseOn: string | null
  id: string
  joinedAt: string
  kindId: string
  left: {
    at: string
    by: string | null
    byAdmin: boolean
    reason: string | null
  } | null
  logins: { connectedAt: string; provider: Service }[]
  name: string | null
  notes: MemberNote[]
  phone: string | null
  registered: boolean
  restrictions: MemberRestriction[]
  signedInAt: string | null
  username: string | null
}

const HOUR = DAY / 24
const at = (days: number, hours = 0) =>
  new Date(Date.now() - days * DAY - hours * HOUR).toISOString()
export const dayAt = (days: number) => at(days).slice(0, 10)

/** Random as the real ones, and always the same. */
const idOf = (index: number) => {
  let seed = (index + 1) * 2_654_435_761
  return Array.from({ length: 4 }, () => {
    seed = (Math.imul(seed ^ (seed >>> 15), 2_246_822_519) + 11) >>> 0
    return seed.toString(16).padStart(8, '0')
  }).join('')
}

const member = (
  index: number,
  name: string | null,
  account: string,
  joined: number,
  more: Partial<DemoMember> = {},
): DemoMember => ({
  ageCheckedAt: at(joined),
  consents: [
    {
      decidedAt: at(joined),
      decision: 'agreed',
      document: 'policy-terms',
      version: 3,
    },
    {
      decidedAt: at(joined),
      decision: 'refused',
      document: 'policy-marketing',
      version: 1,
    },
  ],
  email: `${account}@example.com`,
  eraseOn: null,
  id: idOf(index),
  joinedAt: at(joined, index % 9),
  kindId: 'kind-general',
  left: null,
  logins: [],
  name,
  notes: [],
  phone: `010${String(10_000_000 + ((index * 7_919_993) % 89_999_999))}`,
  registered: false,
  restrictions: [],
  signedInAt: at(Math.min(joined, index % 13), 3),
  username: account,
  ...more,
})

/** Someone who joined with other services, the first one first. */
const through = (joined: number, ...providers: Service[]) => ({
  logins: providers.map((provider, index) => ({
    connectedAt: at(Math.max(0, joined - index * 40)),
    provider,
  })),
  username: null,
})

const FAMILY = ['김', '이', '박', '최', '정', '강', '조', '윤', '장', '임']
const GIVEN = ['서연', '민준', '지우', '하은', '도현', '수아', '예준', '지민']

export function demoPeople(): DemoMember[] {
  const others = Array.from({ length: 34 }, (_, index) => {
    const joined = 60 + index * 11
    return member(
      20 + index,
      `${FAMILY[index % FAMILY.length]}${GIVEN[(index * 3) % GIVEN.length]}`,
      `member${100 + index}`,
      joined,
      {
        ...(index % 4 === 1 && through(joined, 'kakao')),
        ...(index % 7 === 3 && through(joined, 'naver')),
        ...(index % 6 === 5 && { kindId: 'kind-organization' }),
      },
    )
  })
  return [
    member(0, '김하늘', 'sky1004', 2, {
      notes: [
        {
          author: 'editor',
          createdAt: at(1, 9),
          editedAt: null,
          id: 1,
          text: '전화로 확인함. 본인 요청 맞음.',
        },
        {
          author: DEMO_USER,
          createdAt: at(0, 4),
          editedAt: null,
          id: 2,
          text: '안내 메일 보냄.',
        },
      ],
      phone: '01012345678',
      signedInAt: at(0, 14),
    }),
    member(1, '이도윤', 'doyun22', 5, {
      ...through(5, 'kakao', 'naver'),
      phone: null,
    }),
    member(2, '박서준', 'seojun', 26, {
      ...through(26, 'naver'),
      kindId: 'kind-organization',
      restrictions: [
        {
          createdBy: DEMO_USER,
          from: dayAt(1),
          liftedBy: null,
          reason: '게시판에 같은 광고 글을 반복해서 올림',
          status: 'current',
          until: dayAt(-29),
        },
        {
          createdBy: 'editor',
          from: dayAt(20),
          liftedBy: DEMO_USER,
          reason: '댓글로 다른 회원을 비방함',
          status: 'lifted',
          until: dayAt(17),
        },
      ],
    }),
    member(3, '최지우', 'jiwoo.c', 44, through(44, 'google')),
    // Someone whom the service has told nothing about.
    member(4, null, 'nobody', 47, {
      ...through(47, 'apple'),
      email: null,
      phone: null,
    }),
    member(5, '강민재', 'minjae', 52, {
      ageCheckedAt: null,
      consents: [],
      kindId: 'kind-organization',
      registered: true,
      signedInAt: null,
    }),
    member(6, '정하린', 'harin', 300, {
      eraseOn: eraseDay(dayAt(12), 6),
      left: { at: at(12), by: null, byAdmin: false, reason: null },
      signedInAt: at(12, 1),
    }),
    member(7, '한호석', 'hoseok', 520, {
      eraseOn: eraseDay(dayAt(102), 6),
      left: {
        at: at(102),
        by: DEMO_USER,
        byAdmin: true,
        reason: '본인이 전화로 요청',
      },
      signedInAt: at(130),
    }),
    ...others,
  ]
}
