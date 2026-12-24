import type { Locale } from '@/lib/locale'

const TEXT = {
  en: {
    accessYears: 'Visits and personal data',
    back: 'Back to plugins',
    cancel: 'Cancel',
    change: (label: string, from: string, to: string) =>
      `${label} · ${from} → ${to}`,
    changeYears: 'Settings and accounts',
    choices: (years: string[]) => `Kept for · ${years.join(', ')}`,
    confirm: 'Shorten',
    confirmTitle: 'Keep records for a shorter time?',
    deleted: (years: string | undefined, records: number) =>
      `${records.toLocaleString()} ${records === 1 ? 'record' : 'records'} older than ${years ?? 'that'} will be deleted at once.`,
    failed: 'Could not load the settings',
    retry: 'Try again',
    save: 'Save',
    saved: 'Saved.',
    saveFailed: 'Could not save. Try again.',
    title: 'Activity log settings',
    undone: 'Deleted records cannot be restored.',
    years: (count: number) => `${count} ${count === 1 ? 'year' : 'years'}`,
  },
  ko: {
    accessYears: '접속 기록, 개인정보 처리 기록',
    back: '플러그인 목록으로 돌아가기',
    cancel: '취소',
    change: (label: string, from: string, to: string) =>
      `${label} · ${from} → ${to}`,
    changeYears: '설정·계정 변경 기록',
    choices: (years: string[]) => `보관 기간 · ${years.join(', ')}`,
    confirm: '줄이기',
    confirmTitle: '보관 기간을 줄일까요?',
    deleted: (years: string | undefined, records: number) =>
      `${years ? `${years}이` : '보관 기간이'} 지난 기록 ${records.toLocaleString()}건이 바로 지워집니다.`,
    failed: '설정을 불러오지 못했습니다',
    retry: '다시 시도',
    save: '저장',
    saved: '저장했습니다.',
    saveFailed: '저장하지 못했습니다. 다시 시도해 주세요.',
    title: '활동 기록 설정',
    undone: '지운 기록은 되돌릴 수 없습니다.',
    years: (count: number) => `${count}년`,
  },
}

export type RetentionText = (typeof TEXT)['ko']

export const retentionText = (locale: Locale): RetentionText => TEXT[locale]
