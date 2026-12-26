import type { ExportReason } from '@/lib/export-reason'
import type { Locale } from '@/lib/locale'

const TEXT = {
  en: {
    amount: (what: string) => `This downloads ${what}.`,
    cancel: 'Cancel',
    confirm: 'Download',
    counting: 'Counting…',
    detail: 'Details',
    detailMissing: 'Write the details.',
    detailNote: 'Leave out names, phone numbers, and emails.',
    failed: 'Could not make the file. Try again.',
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
  ko: {
    amount: (what: string) => `${what}을 내려받습니다.`,
    cancel: '취소',
    confirm: '내려받기',
    counting: '건수를 세고 있습니다.',
    detail: '자세한 사유',
    detailMissing: '자세한 사유를 입력하세요.',
    detailNote: '이름이나 연락처는 적지 마세요.',
    failed: '파일을 만들지 못했습니다. 다시 시도해 주세요.',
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
}

export const exportText = (locale: Locale) => TEXT[locale]
