import type { Locale } from '@/lib/locale'

export type ErrorKind = 'failed' | 'forbidden' | 'missing'

export const ERROR_CODES: Record<ErrorKind, number> = {
  failed: 500,
  forbidden: 403,
  missing: 404,
}

const TEXT = {
  en: {
    dashboard: 'Go to dashboard',
    retry: 'Try again',
    signIn: 'Go to sign-in',
    titles: {
      failed: 'Something went wrong',
      forbidden: 'You do not have access to this page',
      missing: 'Page not found',
    },
  },
  ko: {
    dashboard: '대시보드로',
    retry: '다시 시도',
    signIn: '로그인 화면으로',
    titles: {
      failed: '일시적인 오류가 발생했습니다',
      forbidden: '이 화면을 볼 권한이 없습니다',
      missing: '페이지를 찾을 수 없습니다',
    },
  },
}

export const errorText = (locale: Locale) => TEXT[locale]

/** A full load repeats the request, and picks up a new version of the site. */
export const retryPage = () => window.location.reload()
