import type { Locale } from '@/lib/locale'

const TEXT = {
  en: {
    alt: 'Alternative text',
    altHelp:
      'Keep it required on sites that must meet web accessibility rules, such as those of public institutions. If it is recommended, content can be published without it and only shows a warning.',
    altOptional: 'Recommended (can be published without it)',
    altRequired: 'Required (cannot be published without it)',
    back: 'Back to plugins',
    check: (count: number) =>
      `Check what you entered (${count} ${count === 1 ? 'field' : 'fields'}).`,
    document: 'Largest document',
    failed: 'Could not load the settings',
    image: 'Largest image',
    limit: (most: number) => `Size of one file · 1 to ${most}MB`,
    limitError: (most: number) => `Enter a number from 1 to ${most}.`,
    retry: 'Try again',
    save: 'Save',
    saveFailed: 'Could not save. Try again.',
    saved: 'Saved.',
    title: 'Media settings',
  },
  ko: {
    alt: '대체 텍스트',
    altHelp:
      '공공기관처럼 웹 접근성을 지켜야 하는 사이트는 필수로 두세요. 권장으로 두면 비워도 게시할 수 있고 경고만 보입니다.',
    altOptional: '권장 (비워도 게시할 수 있음)',
    altRequired: '필수 (비우면 게시할 수 없음)',
    back: '플러그인 목록으로 돌아가기',
    check: (count: number) => `입력 내용을 확인하세요 (${count}개)`,
    document: '문서 최대 크기',
    failed: '설정을 불러오지 못했습니다',
    image: '이미지 최대 크기',
    limit: (most: number) => `파일 하나의 크기 · 1~${most}MB`,
    limitError: (most: number) => `1~${most}MB 사이로 입력하세요.`,
    retry: '다시 시도',
    save: '저장',
    saveFailed: '저장하지 못했습니다. 다시 시도해 주세요.',
    saved: '저장했습니다.',
    title: '미디어 설정',
  },
}

export const settingsText = (locale: Locale) => TEXT[locale]
