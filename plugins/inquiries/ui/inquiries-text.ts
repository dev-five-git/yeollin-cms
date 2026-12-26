import type { Locale } from '@/lib/locale'

import type { InquiryState } from './api'

const inquiries = (count: number) =>
  `${count.toLocaleString()} ${count === 1 ? 'inquiry' : 'inquiries'}`

const TEXT = {
  en: {
    amount: inquiries,
    columns: {
      answers: 'Answers',
      assignee: 'Assignee',
      body: 'Inquiry',
      email: 'Email',
      files: 'Attached files',
      name: 'Name',
      number: 'No.',
      received: 'Received',
      state: 'State',
      title: 'Title',
    },
    days: { empty: 'Received any day', label: 'Received' },
    download: 'Download Excel',
    downloaded: (count: number) =>
      `Downloaded the Excel file (${inquiries(count)}).`,
    empty: 'No inquiries yet',
    everyInquiry: 'All inquiries',
    everyMember: 'Everyone',
    everyState: 'All',
    everyone: 'All assignees',
    exportNote:
      'The file holds personal data, so the activity log keeps the reason.',
    fileName: 'Inquiries',
    goneAccount: 'Deleted account',
    /** What happens to them with the account. Without a count nobody could tell. */
    leftOpen: (count?: number) =>
      count === undefined
        ? 'The inquiries they look after have nobody then.'
        : `The ${inquiries(count)} they look after ${count === 1 ? 'has' : 'have'} nobody then.`,
    lookedAfterBy: (name: string) => `assigned to ${name}`,
    mailFailed: 'Mail not sent',
    me: 'Me',
    member: 'Member',
    menu: 'More',
    nobody: 'Nobody',
    none: 'No inquiries match the filters',
    /** Without anything while it loads. */
    ofMember: (name?: null | string) =>
      name === null ? 'Member without a name' : `Member ${name ?? ''}`.trim(),
    search: 'Title or person',
    states: {
      done: 'Done',
      received: 'Received',
      working: 'In progress',
    } satisfies Record<InquiryState, string>,
    title: 'Inquiries',
    total: (count: number) => `${count.toLocaleString()} in all`,
  },
  ko: {
    amount: (count: number) => `문의 ${count.toLocaleString()}건`,
    columns: {
      answers: '답변',
      assignee: '담당자',
      body: '문의 내용',
      email: '이메일',
      files: '첨부 파일',
      name: '이름',
      number: '번호',
      received: '접수일',
      state: '상태',
      title: '제목',
    },
    days: { empty: '접수일 전체', label: '접수일' },
    download: '엑셀 내려받기',
    downloaded: (count: number) =>
      `엑셀을 내려받았습니다(${count.toLocaleString()}건)`,
    empty: '아직 들어온 문의가 없습니다',
    everyInquiry: '문의 모두 보기',
    everyMember: '회원 전체',
    everyState: '전체',
    everyone: '담당자 전체',
    exportNote: '개인정보가 들어 있어 사유를 활동 기록에 남깁니다.',
    fileName: '문의',
    goneAccount: '지운 계정',
    leftOpen: (count?: number) =>
      `맡고 있던 문의${count === undefined ? '는' : ` ${count.toLocaleString()}건은`} '담당자 없음'으로 바뀝니다.`,
    lookedAfterBy: (name: string) => `담당자 ${name}`,
    mailFailed: '답변 메일 실패',
    me: '나',
    member: '회원',
    menu: '더 보기',
    nobody: '담당자 없음',
    none: '조건에 맞는 문의가 없습니다',
    ofMember: (name?: null | string) =>
      `회원 ${name === null ? '이름 없음' : (name ?? '')}`.trim(),
    search: '제목·문의자로 검색',
    states: {
      done: '완료',
      received: '접수',
      working: '처리 중',
    } satisfies Record<InquiryState, string>,
    title: '1:1 문의',
    total: (count: number) => `총 ${count.toLocaleString()}건`,
  },
}

export type InquiriesText = (typeof TEXT)['ko']
export const inquiriesText = (locale: Locale): InquiriesText => TEXT[locale]
