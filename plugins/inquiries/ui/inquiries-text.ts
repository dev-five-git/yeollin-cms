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
    everyState: 'All',
    everyone: 'All assignees',
    exportNote:
      'The file holds personal data, so the activity log keeps the reason.',
    fileName: 'Inquiries',
    goneAccount: 'Deleted account',
    lookedAfterBy: (name: string) => `assigned to ${name}`,
    mailFailed: 'Mail not sent',
    me: 'Me',
    menu: 'More',
    nobody: 'Nobody',
    none: 'No inquiries match the filters',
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
    everyState: '전체',
    everyone: '담당자 전체',
    exportNote: '개인정보가 들어 있어 사유를 활동 기록에 남깁니다.',
    fileName: '문의',
    goneAccount: '지운 계정',
    lookedAfterBy: (name: string) => `담당자 ${name}`,
    mailFailed: '답변 메일 실패',
    me: '나',
    menu: '더 보기',
    nobody: '담당자 없음',
    none: '조건에 맞는 문의가 없습니다',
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
