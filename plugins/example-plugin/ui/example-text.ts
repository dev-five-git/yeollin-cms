import type { Locale } from '@/lib/locale'

const TEXT = {
  en: {
    items: {
      created: (day: string) => `Created ${day}`,
      failed: 'Could not load the items',
      retry: 'Try again',
      title: 'Items',
    },
    settings: {
      maintenance: 'Maintenance mode',
      message: 'Message on the first page',
      messageHelp: 'An example of how settings are saved. No page shows it',
      off: 'Off',
      on: 'On',
      saveFailed: 'Could not save. Try again in a moment.',
      title: 'Example settings',
    },
    title: 'Example',
    welcome: {
      text: 'This plugin shows how the pages, the API, and the settings of a plugin are made. Leave it out of the application of a customer.',
      title: 'An example for developers',
    },
  },
  ko: {
    items: {
      created: (day: string) => `${day}에 만듦`,
      failed: '항목을 불러오지 못했습니다',
      retry: '다시 시도',
      title: '항목',
    },
    settings: {
      maintenance: '점검 모드',
      message: '첫 화면의 인사말',
      messageHelp:
        '저장하는 방법을 보여 주는 예입니다. 화면에는 나오지 않습니다',
      off: '사용 안 함',
      on: '사용',
      saveFailed: '저장하지 못했습니다. 잠시 뒤 다시 시도하세요.',
      title: '예제 설정',
    },
    title: '예제',
    welcome: {
      text: '플러그인의 화면, API, 설정을 만드는 방법을 보여 줍니다. 고객사에 납품하는 앱에서는 빼세요.',
      title: '개발자용 예제입니다',
    },
  },
}

export const exampleText = (locale: Locale) => TEXT[locale]
