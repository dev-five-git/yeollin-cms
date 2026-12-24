import type { PeriodPicker } from '@devup-ui/components'
import type { ComponentProps } from 'react'

import type { Locale } from '@/lib/locale'

type PeriodText = NonNullable<ComponentProps<typeof PeriodPicker>['labels']>

const TEXT: Record<Locale, PeriodText> = {
  en: {
    back: 'Back',
    calendar: 'Choose a period',
    cancel: 'Cancel',
    close: 'Close',
    confirm: 'Confirm',
    day: 'Day',
    done: 'Done',
    end: 'Last day',
    missing: 'There is no such date.',
    month: 'Month',
    next: 'Next',
    nextMonth: 'Next month',
    open: 'Open the calendar',
    order: 'The last day is before the first.',
    outOfRange: (_min: string, max: string) => `Pick a date up to ${max}.`,
    previous: 'Back',
    previousMonth: 'Previous month',
    reset: 'Start over',
    start: 'First day',
    today: 'Today',
    tooLong: () => 'You can pick up to 3 years.',
    year: 'Year',
  },
  ko: {
    back: '이전',
    calendar: '기간 고르기',
    cancel: '취소',
    close: '닫기',
    confirm: '확인',
    day: '일',
    done: '완료',
    end: '끝나는 날',
    missing: '없는 날짜입니다.',
    month: '월',
    next: '다음',
    nextMonth: '다음 달',
    open: '달력 열기',
    order: '끝나는 날이 시작하는 날보다 빠릅니다.',
    outOfRange: (_min: string, max: string) =>
      `${max}까지의 날짜를 골라 주세요.`,
    previous: '이전',
    previousMonth: '이전 달',
    reset: '다시 고르기',
    start: '시작하는 날',
    today: '오늘',
    tooLong: () => '3년까지 고를 수 있습니다.',
    year: '년',
  },
}

export const periodText = (locale: Locale) => TEXT[locale]
