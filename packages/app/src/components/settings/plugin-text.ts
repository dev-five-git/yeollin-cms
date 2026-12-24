import type { Locale } from '@/lib/locale'
import { asObject, listed } from '@/lib/particles'

const TEXT = {
  en: {
    apis: 'Public API',
    back: 'Back to plugins',
    check: (count: number) => `Check what you entered (${count})`,
    count: (count: number) => `${count} plugins are part of this build`,
    failed: 'Could not load the settings',
    hidden: 'Hidden from the menu',
    menu: 'Menu',
    menuHelp: (names: string[], kept: string) =>
      `If this is off, the menu does not show ${names.join(' and ')}. ${kept}`,
    menus: 'In the menu',
    menuShown: 'Show in the menu',
    none: 'None',
    noSettings: 'No settings',
    off: 'Off',
    on: 'On',
    range: (least: number, most: number) => `From ${least} to ${most}`,
    rangeError: (least: number, most: number) =>
      `Enter a number from ${least} to ${most}.`,
    retry: 'Try again',
    save: 'Save',
    saved: 'Saved.',
    saveFailed: 'Could not save. Try again.',
    settings: 'Settings',
    settingsOf: (name: string) => `${name} settings`,
    stays: {
      media: 'Files and the public API stay as they are.',
      other: 'Data and the public API stay as they are.',
      site: 'What is set stays as it is.',
    },
    title: 'Plugins',
  },
  ko: {
    apis: '공개 API',
    back: '플러그인 목록으로 돌아가기',
    check: (count: number) => `입력 내용을 확인하세요 (${count}개)`,
    count: (count: number) => `조립할 때 넣은 플러그인 ${count}개`,
    failed: '설정을 불러오지 못했습니다',
    hidden: '메뉴 숨김',
    menu: '메뉴',
    menuHelp: (names: string[], kept: string) =>
      `끄면 왼쪽 메뉴에서 ${asObject(listed(names))} 숨깁니다. ${kept}`,
    menus: '만드는 메뉴',
    menuShown: '메뉴 표시',
    none: '없음',
    noSettings: '설정 없음',
    off: '사용 안 함',
    on: '사용',
    range: (least: number, most: number) => `${least}~${most}`,
    rangeError: (least: number, most: number) =>
      `${least}~${most} 사이로 입력하세요.`,
    retry: '다시 시도',
    save: '저장',
    saved: '저장했습니다.',
    saveFailed: '저장하지 못했습니다. 다시 시도해 주세요.',
    settings: '설정',
    settingsOf: (name: string) => `${name} 설정`,
    stays: {
      media: '올린 파일과 공개 API는 그대로입니다.',
      other: '데이터와 공개 API는 그대로입니다.',
      site: '정한 값은 그대로입니다.',
    },
    title: '플러그인',
  },
}

export type PluginText = (typeof TEXT)['ko']

export const pluginText = (locale: Locale): PluginText => TEXT[locale]
