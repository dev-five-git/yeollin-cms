import type { Locale } from '@/lib/locale'

/** As many letters as the server takes. */
export const MOST_ADMIN_NAME_LETTERS = 40

const TEXT = {
  en: {
    change: 'Change file',
    logo: 'Logo',
    logoHelp: 'PNG, up to 2 MB, at least 80px high',
    logos: { dark: 'For dark backgrounds', light: 'For light backgrounds' },
    mistakes: {
      content: (name: string) =>
        `${name} is not a PNG file. Save it as a PNG again and upload that.`,
      format: (name: string) =>
        `${name} has a format that cannot be used. Upload a PNG.`,
      height: () => 'The image must be at least 80px high.',
      size: () => 'The file can have at most 2 MB.',
    },
    name: 'Name of the admin',
    nameHelp:
      'Shown next to the logo and on the sign-in page. Without one it is the name of the site and Admin.',
    noLogo: 'Without a logo the first letter of the site is shown.',
    remove: 'Delete',
    saved: 'Saved the branding.',
    shared: {
      dark: 'This is the logo for light backgrounds. Upload one that fits dark backgrounds if it is hard to see.',
      light:
        'This is the logo for dark backgrounds. Upload one that fits light backgrounds if it is hard to see.',
    },
    title: 'Branding',
    upload: 'Upload file',
  },
  ko: {
    change: '파일 바꾸기',
    logo: '로고',
    logoHelp: 'PNG, 2MB 이하, 높이 80px 이상',
    logos: { dark: '어두운 배경용', light: '밝은 배경용' },
    mistakes: {
      content: (name: string) =>
        `${name}는 PNG 파일이 아닙니다. PNG로 다시 저장해서 올리세요.`,
      format: (name: string) =>
        `${name}는 올릴 수 없는 형식입니다. PNG를 올리세요.`,
      height: () => '높이가 80px 이상이어야 합니다.',
      size: () => '2MB 이하만 올릴 수 있습니다.',
    },
    name: '관리자 이름',
    nameHelp:
      '로고 옆과 로그인 화면에 보입니다. 비우면 사이트 이름에 관리자를 붙여 씁니다.',
    noLogo: '로고가 없으면 사이트 이름의 첫 글자를 보여 줍니다.',
    remove: '삭제',
    saved: '브랜딩을 저장했습니다.',
    /** Under the preview for the background without a logo of its own. */
    shared: {
      dark: '밝은 배경용 로고를 함께 씁니다. 잘 안 보이면 어두운 배경에 맞는 로고를 올리세요.',
      light:
        '어두운 배경용 로고를 함께 씁니다. 잘 안 보이면 밝은 배경에 맞는 로고를 올리세요.',
    },
    title: '브랜딩',
    upload: '파일 올리기',
  },
}

export type BrandingText = (typeof TEXT)['ko']

export const brandingText = (locale: Locale): BrandingText => TEXT[locale]
