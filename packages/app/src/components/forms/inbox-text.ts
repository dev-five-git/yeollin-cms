import type { AnswerValue, ExportReason, FieldKind } from '@/lib/forms'
import type { Locale } from '@/lib/locale'

const TEXT = {
  en: {
    agreed: 'Agreed',
    allForms: 'All forms',
    answers: 'Answers',
    cancel: 'Cancel',
    checked: { no: 'Not checked', yes: 'Checked' },
    close: 'Close the response',
    custom: 'Choose days',
    delete: 'Delete',
    deleted: 'Deleted the response.',
    deleteFailed: 'Could not delete the response. Try again.',
    deleteNote: 'The answers and attached files are removed at once.',
    deleteTitle: 'Delete this response?',
    disagreed: 'Did not agree',
    download: 'Download Excel',
    downloaded: (count: number) =>
      `Downloaded the Excel file (${count} ${count === 1 ? 'response' : 'responses'}).`,
    downloadFailed: 'Could not make the file. Try again.',
    empty: 'No responses yet',
    export: {
      confirm: 'Download',
      detail: 'Details',
      detailMissing: 'Write the details.',
      note: 'The responses hold personal data, so the activity log keeps the reason.',
      optional: '(optional)',
      reason: 'Reason',
      reasonMissing: 'Choose a reason.',
      reasons: {
        audit: 'Audit or inspection',
        other: 'Other',
        personRequest: 'Request of the person',
        report: 'Internal report or statistics',
        work: 'Work (answers, notices)',
      } satisfies Record<ExportReason, string>,
      title: 'Why do you need the file?',
      unchosen: 'Choose a reason',
    },
    failed: 'Could not load the response',
    file: (name: string) => `Download ${name}`,
    fileFailed: 'Could not download the file. Try again.',
    form: 'Form',
    hideDetails: 'Hide',
    menu: 'More',
    noneInPeriod: 'No responses in this period',
    notAsked: 'Not asked',
    number: 'Number',
    ofForm: (form: string, time: string) => `${form} · sent ${time}`,
    period: 'Period',
    periods: {
      1: 'Today',
      7: 'Last 7 days',
      30: 'Last 30 days',
      90: 'Last 90 days',
    },
    response: (number: number) => `Response #${number}`,
    search: 'Search in the answers',
    sent: 'Sent',
    sentAt: (time: string) => `Sent ${time}`,
    showDetails: 'What was shown',
    title: 'Responses',
    undone: 'This cannot be undone.',
  },
  ko: {
    agreed: '동의함',
    allForms: '모든 폼',
    answers: '응답 내용',
    cancel: '취소',
    checked: { no: '체크 안 함', yes: '체크함' },
    close: '응답 닫기',
    custom: '직접 고르기',
    delete: '삭제',
    deleted: '응답을 삭제했습니다.',
    deleteFailed: '응답을 삭제하지 못했습니다. 다시 시도해 주세요.',
    deleteNote: '받은 내용과 첨부 파일이 바로 지워집니다.',
    deleteTitle: '응답을 삭제할까요?',
    disagreed: '동의 안 함',
    download: '엑셀 내려받기',
    downloaded: (count: number) => `엑셀을 내려받았습니다(${count}건)`,
    downloadFailed: '파일을 만들지 못했습니다. 다시 시도해 주세요.',
    empty: '아직 받은 응답이 없습니다',
    export: {
      confirm: '내려받기',
      detail: '자세한 사유',
      detailMissing: '자세한 사유를 입력하세요.',
      note: '개인정보가 들어 있어 사유를 활동 기록에 남깁니다.',
      optional: '(선택)',
      reason: '사유',
      reasonMissing: '사유를 고르세요.',
      reasons: {
        audit: '감사·점검 제출',
        other: '기타',
        personRequest: '본인 요청 대응',
        report: '내부 보고·통계',
        work: '업무 처리(답변·안내)',
      } satisfies Record<ExportReason, string>,
      title: '내려받는 사유를 입력하세요',
      unchosen: '사유를 고르세요',
    },
    failed: '응답을 불러오지 못했습니다',
    file: (name: string) => `${name} 내려받기`,
    fileFailed: '파일을 내려받지 못했습니다. 다시 시도해 주세요.',
    form: '폼',
    hideDetails: '접기',
    menu: '더 보기',
    noneInPeriod: '이 기간에 받은 응답이 없습니다',
    notAsked: '묻지 않음',
    number: '번호',
    ofForm: (form: string, time: string) => `${form} · ${time} 제출`,
    period: '기간',
    periods: { 1: '오늘', 7: '최근 7일', 30: '최근 30일', 90: '최근 90일' },
    response: (number: number) => `응답 #${number}`,
    search: '응답 내용으로 검색',
    sent: '제출 일시',
    sentAt: (time: string) => `${time} 제출`,
    showDetails: '보여 준 내용',
    title: '응답함',
    undone: '삭제하면 되돌릴 수 없습니다.',
  },
}

export type InboxText = (typeof TEXT)['ko']

export const inboxText = (locale: Locale): InboxText => TEXT[locale]

/** An answer in words. Empty ones give nothing. */
export function answerText(
  kind: FieldKind,
  value: AnswerValue | undefined,
  text: InboxText,
): string {
  if (kind === 'consent') {
    // Everyone who was asked has an answer, so this was asked later.
    if (typeof value !== 'boolean') return text.notAsked
    return value ? text.agreed : text.disagreed
  }
  if (typeof value === 'boolean') {
    return value ? text.checked.yes : text.checked.no
  }
  if (Array.isArray(value)) return value.join(', ')
  return value === null || value === undefined ? '' : String(value)
}

/** Date and time at the site, such as 2026-10-26 13:20. */
export const sentTime = (value: string, timeZone: string) =>
  new Intl.DateTimeFormat('sv-SE', {
    dateStyle: 'short',
    timeStyle: 'short',
    timeZone,
  }).format(new Date(value))
