import type { Locale } from '@/lib/locale'

/** As many letters as the server takes. */
export const MOST_NAME_LETTERS = 50

const TEXT = {
  en: {
    name: 'Site name',
    nameHelp: `Used as the name of the admin and in the public API. Up to ${MOST_NAME_LETTERS} letters`,
    nameMissing: 'Enter the name of the site.',
    title: 'Site settings',
    zone: 'Time zone',
    zoneHelp:
      'Dates and times are shown in this time zone. "Today" on the dashboard follows it as well.',
  },
  ko: {
    name: '사이트 이름',
    nameHelp: `관리자 화면 이름과 공개 API에 쓰입니다. 최대 ${MOST_NAME_LETTERS}자`,
    nameMissing: '사이트 이름을 입력하세요.',
    title: '사이트 설정',
    zone: '시간대',
    zoneHelp:
      '날짜와 시각을 이 시간대로 보여 줍니다. 대시보드의 오늘도 이 시간대가 기준입니다.',
  },
}

export const siteText = (locale: Locale) => TEXT[locale]
