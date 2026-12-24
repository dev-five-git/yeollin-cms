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
    saveFailed: 'Could not save. Try again.',
    settings: 'Settings',
    settingsOf: (name: string) => `${name} settings`,
    stays: 'Data and the public API stay as they are.',
    staysOf: {
      media: 'Files and the public API stay as they are.',
      redirects: 'Redirects keep working.',
      search: 'It still opens by its address.',
      site: 'What is set stays as it is.',
      trash: 'Deleted items are still kept for 30 days.',
      webhooks: 'Webhooks are still sent.',
    } as Record<string, string>,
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
    saveFailed: '저장하지 못했습니다. 다시 시도해 주세요.',
    settings: '설정',
    settingsOf: (name: string) => `${name} 설정`,
    stays: '데이터와 공개 API는 그대로입니다.',
    /** By plugin, where that does not tell what people would worry about. */
    staysOf: {
      media: '올린 파일과 공개 API는 그대로입니다.',
      redirects: '등록한 리다이렉트는 계속 동작합니다.',
      search: '주소로 들어오면 그대로 쓸 수 있습니다.',
      site: '정한 값은 그대로입니다.',
      trash: '지운 항목은 그대로 30일 동안 보관합니다.',
      webhooks: '등록한 웹훅은 계속 보냅니다.',
    } as Record<string, string>,
    title: '플러그인',
  },
}

export type PluginText = (typeof TEXT)['ko']

export const pluginText = (locale: Locale): PluginText => TEXT[locale]
