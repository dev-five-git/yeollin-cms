import type { Note } from '@/components/notes/NotesCard'
import { DAY, DEMO_USER } from '@/lib/demo'

import type {
  InquiryDraft,
  InquiryReply,
  InquiryState,
  StoredFile,
} from './api'

/** An inquiry as the server keeps it. */
export interface DemoInquiry {
  answers: InquiryReply[]
  assignee: string | null
  body: string
  createdAt: string
  draft: InquiryDraft | null
  draftRevision: number
  email: string
  eraseOn: string | null
  files: StoredFile[]
  id: string
  name: string
  notes: Note[]
  number: number
  state: InquiryState
  title: string
}

const HOUR = DAY / 24
/** Another administrator of the demo. */
const EDITOR = 'editor'
const at = (hours: number) => new Date(Date.now() - hours * HOUR).toISOString()

/** Random as the real ones, and always the same. */
const idOf = (index: number) => {
  let seed = (index + 41) * 2_654_435_761
  return Array.from({ length: 4 }, () => {
    seed = (Math.imul(seed ^ (seed >>> 15), 2_246_822_519) + 11) >>> 0
    return seed.toString(16).padStart(8, '0')
  }).join('')
}

const inquiry = (
  number: number,
  hours: number,
  [name, email]: [string, string],
  title: string,
  body: string,
  more: Partial<DemoInquiry> = {},
): DemoInquiry => ({
  answers: [],
  assignee: null,
  body,
  createdAt: at(hours),
  draft: null,
  draftRevision: 0,
  email,
  eraseOn: null,
  files: [],
  id: idOf(number),
  name,
  notes: [],
  number,
  state: 'received',
  title,
  ...more,
})

const answer = (
  number: number,
  hours: number,
  text: string,
  more: Partial<InquiryReply> = {},
): InquiryReply => ({
  author: DEMO_USER,
  body: `<p>${text}</p>`,
  createdAt: at(hours),
  failure: null,
  id: idOf(1000 + number),
  state: 'sent',
  ...more,
})

/** The latest first. */
export const demoInquiries = (): DemoInquiry[] => [
  inquiry(
    812,
    3,
    ['이도윤', 'doyun.lee@example.com'],
    '교육 프로그램 환불 요청',
    '11월 도예 교실을 신청했는데 일정이 겹쳐서 갈 수 없게 되었습니다.\n환불받으려면 어떻게 해야 하나요?',
    {
      files: [{ id: idOf(2812), name: '신청 확인서.pdf', sizeBytes: 184_320 }],
    },
  ),
  inquiry(
    811,
    5,
    ['김하늘', 'sky1004@example.com'],
    '단체 관람 예약 문의',
    '중학교 2학년 25명이 11월 14일 오전에 가려고 합니다.\n해설도 함께 신청할 수 있을까요?',
    {
      answers: [
        answer(
          811,
          2,
          '20명 이상은 2주 전까지 예약하실 수 있습니다. 해설은 오전 10시와 11시에 있습니다.',
          { failure: 'noAnswer', state: 'failed' },
        ),
      ],
      assignee: DEMO_USER,
      state: 'working',
    },
  ),
  inquiry(
    810,
    19,
    ['박서준', 'seojun.park@example.com'],
    '주차장 이용 시간 문의',
    '전시가 끝난 뒤에도 주차장을 쓸 수 있나요?',
    {
      answers: [
        answer(
          810,
          16,
          '주차장은 밤 9시까지 열려 있습니다. 전시 관람객은 3시간까지 무료입니다.',
          { author: EDITOR },
        ),
      ],
      assignee: EDITOR,
      state: 'done',
    },
  ),
  inquiry(
    809,
    52,
    ['최지우', 'jiwoo.choi@example.com'],
    '유아차를 빌릴 수 있나요?',
    '두 살 아이와 함께 갑니다. 유아차를 빌려주시는지 궁금합니다.',
    {
      answers: [
        answer(
          809,
          47,
          '1층 안내 데스크에서 무료로 빌려드립니다. 수량이 많지 않아 일찍 오시는 것이 좋습니다.',
          { author: EDITOR },
        ),
      ],
      assignee: EDITOR,
      state: 'done',
    },
  ),
  inquiry(
    808,
    75,
    ['정하린', 'harin.jung@example.com'],
    '전시 도록 구입',
    '지난봄 전시의 도록을 지금도 살 수 있나요?',
    {
      assignee: DEMO_USER,
      draft: {
        body: '<p>지난봄 전시의 도록은 1층 가게에서 사실 수 있습니다.</p>',
        replyId: null,
        savedAt: at(70),
        savedBy: EDITOR,
      },
      draftRevision: 1,
      notes: [
        {
          author: EDITOR,
          createdAt: at(71),
          editedAt: null,
          id: 1,
          text: '가게에 남은 수량을 확인함. 12권.',
        },
        {
          author: DEMO_USER,
          createdAt: at(69),
          editedAt: null,
          id: 2,
          text: '택배로도 보낼 수 있는지 알아보는 중.',
        },
      ],
      state: 'working',
    },
  ),
  inquiry(
    807,
    24 * 5,
    ['한지민', 'jimin.han@example.com'],
    '대관 신청 절차 문의',
    '동호회 사진전을 열고 싶습니다.\n전시실을 빌리려면 언제까지 신청해야 하나요?',
    {
      answers: [
        answer(
          807,
          24 * 4.8,
          '전시실 대관은 석 달 전까지 신청하실 수 있습니다. 신청서는 누리집의 자료실에 있습니다.',
          { author: EDITOR, failure: 'noAnswer', state: 'failed' },
        ),
      ],
      assignee: EDITOR,
      // Written while the mail with the answer above was still on its way.
      draft: {
        body: '<p>내년 3월 첫 주는 비어 있습니다. 원하시면 전화로 먼저 잡아 두실 수 있습니다.</p>',
        replyId: null,
        savedAt: at(24 * 4.7),
        savedBy: EDITOR,
      },
      draftRevision: 1,
      state: 'working',
    },
  ),
  inquiry(
    806,
    24 * 9,
    ['오세훈', 'sehun.oh@example.com'],
    '자원봉사 신청',
    '주말에 안내 봉사를 하고 싶습니다. 어떻게 신청하나요?',
    {
      answers: [
        answer(
          806,
          24 * 8.8,
          '자원봉사는 매달 첫째 주에 모집합니다. 누리집의 소식에서 신청하실 수 있습니다.',
          { failure: 'mailboxFull', state: 'failed' },
        ),
        answer(
          1806,
          24 * 6,
          '다음 달 모집을 시작했습니다. 이달 말까지 신청해 주세요.',
        ),
      ],
      assignee: DEMO_USER,
      state: 'done',
    },
  ),
  inquiry(
    805,
    24 * 38,
    ['Emma Wilson', 'emma.wilson@example.com'],
    'English guided tours',
    'Do you have guided tours in English on weekends?',
    {
      answers: [
        answer(
          805,
          24 * 37,
          'Yes, every Saturday at 2 p.m. You do not have to book.',
        ),
      ],
      assignee: DEMO_USER,
      state: 'done',
    },
  ),
]
