import type { Locale } from '@/lib/locale'

const TEXT = {
  en: {
    account: 'My account',
    closeMenu: 'Close menu',
    demo: 'Demo · changes stay in this tab',
    language: 'Language',
    menu: 'Menu',
    openMenu: 'Open menu',
    reset: 'Reset demo',
    signOut: 'Sign out',
    skip: 'Skip to content',
    title: 'Yeollin CMS Admin',
  },
  ko: {
    account: '내 계정',
    closeMenu: '메뉴 닫기',
    demo: '체험용 · 이 탭에만 저장됩니다',
    language: '화면 언어',
    menu: '메뉴',
    openMenu: '메뉴 열기',
    reset: '처음 상태로',
    signOut: '로그아웃',
    skip: '본문으로 건너뛰기',
    title: 'Yeollin CMS 관리자',
  },
} satisfies Record<Locale, Record<string, string>>

export const shellText = (locale: Locale) => TEXT[locale]
