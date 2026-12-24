import { shownText } from '@/components/shown/shown-text'
import type { Locale } from '@/lib/locale'

export const BANNER = { en: 'banner', ko: '배너' }

const ko = {
  empty: '이 위치에 등록한 배너가 없습니다',
  images: {
    error: 'PC 화면이나 모바일 화면 이미지 중 하나는 고르세요.',
    help: '하나만 올려도 됩니다. 하나만 올리면 다른 화면에서는 그 이미지를 가운데 기준으로 잘라 씁니다.',
    helpIn: (owner: string, language: string) =>
      `${owner} 이미지를 미리 넣었습니다. ${language} 이미지가 따로 있으면 바꾸세요.`,
    mobile: '모바일 화면',
    mobileMissing: '비워 두면 PC 이미지를 잘라 씁니다',
    title: '이미지',
    wide: 'PC 화면',
    wideMissing: '비워 두면 모바일 이미지를 잘라 씁니다',
  },
  linkCard: {
    placeholder: '예: /news/festival-2026 또는 https://…',
    title: '링크',
  },
  locked: {
    alt: '대체 텍스트를 쓰면 체크할 수 있습니다. 체크한 번역만 사이트에 나갑니다.',
    both: '이미지를 고르고 대체 텍스트를 쓰면 체크할 수 있습니다. 체크한 번역만 사이트에 나갑니다.',
    image:
      '이미지를 고르면 체크할 수 있습니다. 체크한 번역만 사이트에 나갑니다.',
  },
  name: {
    error: '배너 이름을 입력하세요.',
    help: '관리용 이름입니다. 사이트에는 보이지 않습니다.',
    label: '배너 이름',
    placeholder: '예: 시민 문화 축제',
  },
  position: '위치',
  positions: {
    add: '위치 추가',
    added: '위치를 추가했습니다.',
    banners: (count: number) => `${count}개`,
    bannersOf: (count: number) => `배너 ${count}개`,
    confirm: '추가',
    deleted: '위치를 삭제했습니다.',
    deleteText: (slug: string) =>
      `사이트가 이 주소 이름(${slug})으로 배너를 가져가고 있으면 그 자리가 비게 됩니다. 되돌릴 수 없습니다.`,
    deleteTitle: '위치를 삭제할까요?',
    help: '배너 목록의 탭이 이 순서대로 보입니다. 사이트는 주소 이름으로 배너를 가져갑니다.',
    inUse: (name: string, count: number, inTrash: number, kept: boolean) =>
      `'${name}'에 배너가 ${count}개${inTrash > 0 ? `, 휴지통에 ${inTrash}개` : ''} 있습니다. 모두 다른 위치로 ${kept ? '옮긴' : '옮기거나 삭제한'} 뒤에 다시 해 주세요.`,
    inUseTitle: '위치를 지울 수 없습니다',
    inUseTrash: (inTrash: number) =>
      `삭제해서 비우려면 휴지통에서도 영구 삭제해야 합니다.${inTrash > 0 ? ' 휴지통에 있는 배너는 복원해야 옮길 수 있습니다.' : ''}`,
    last: '배너를 둘 위치가 하나는 있어야 합니다. 새 위치를 추가한 뒤에 다시 해 주세요.',
    onlyInTrash: (name: string, count: number) =>
      `'${name}'의 배너 ${count}개가 휴지통에 있습니다. 영구 삭제하거나, 복원해서 다른 위치로 옮긴 뒤에 다시 해 주세요.`,
    name: '위치 이름',
    nameError: '위치 이름을 입력하세요.',
    namePlaceholder: '예: 메인 하단',
    rename: '이름 바꾸기',
    renamed: '이름을 바꿨습니다.',
    showBanners: '배너 보기',
    showTrash: '휴지통 보기',
    slug: '주소 이름',
    slugError: '영어 소문자, 숫자, 하이픈(-)만 쓸 수 있습니다.',
    slugHelp:
      '사이트가 공개 API에서 이 위치를 부르는 이름입니다. 영어 소문자, 숫자, 하이픈을 쓰고, 만든 뒤에는 바꿀 수 없습니다.',
    slugPlaceholder: '예: main-bottom',
    slugTaken: '이미 쓰고 있는 주소 이름입니다. 다른 이름을 입력하세요.',
    title: '배너 위치',
  },
  preview: '미리보기',
  saved: { options: '노출 설정' },
  settings: '배너 설정',
  source: (owner: string) => `${owner} 이미지나 링크가 바뀌었습니다`,
}

const en: typeof ko = {
  empty: 'No banners in this position',
  images: {
    error: 'Choose an image for wide screens or for phones.',
    help: 'One is enough. The other screens then show it cut around its middle.',
    helpIn: (owner, language) =>
      `The ${owner} images are filled in. Change them if there are others in ${language}.`,
    mobile: 'Phones',
    mobileMissing: 'Phones show the wide image, cut to fit',
    title: 'Images',
    wide: 'Wide screens',
    wideMissing: 'Wide screens show the phone image, cut to fit',
  },
  linkCard: {
    placeholder: 'Such as: /news/festival-2026 or https://…',
    title: 'Link',
  },
  locked: {
    alt: 'Can be checked once the alternative text is written. Only checked translations are on the site.',
    both: 'Can be checked once there are an image and its alternative text. Only checked translations are on the site.',
    image:
      'Can be checked once there is an image. Only checked translations are on the site.',
  },
  name: {
    error: 'Enter a name for the banner.',
    help: 'For administrators. The site does not show it.',
    label: 'Banner name',
    placeholder: 'Such as: Culture festival',
  },
  position: 'Position',
  positions: {
    add: 'Add position',
    added: 'Added the position.',
    banners: (count) => String(count),
    bannersOf: (count) => `${count} ${count === 1 ? 'banner' : 'banners'}`,
    confirm: 'Add',
    deleted: 'Deleted the position.',
    deleteText: (slug) =>
      `If the site asks for "${slug}", that place is empty from now on. It cannot be undone.`,
    deleteTitle: 'Delete this position?',
    help: 'The tabs of the banners are in this order. Sites ask for banners by the slug.',
    inUse: (name, count, inTrash, kept) =>
      `"${name}" has ${count} ${count === 1 ? 'banner' : 'banners'}${inTrash > 0 ? ` and ${inTrash} in the trash` : ''}. First move all of them to another position${kept ? '' : ', or delete them'}.`,
    inUseTitle: 'This position cannot be deleted',
    inUseTrash: (inTrash) =>
      `If you delete them instead, delete them for good in the trash as well.${inTrash > 0 ? ' Those in the trash can only move once you restore them.' : ''}`,
    last: 'Banners need at least one position. Add another one first.',
    onlyInTrash: (name, count) =>
      `The trash has ${count} ${count === 1 ? 'banner' : 'banners'} of "${name}". First delete them for good, or restore them and move them to another position.`,
    name: 'Position name',
    nameError: 'Enter a name for the position.',
    namePlaceholder: 'Such as: Main bottom',
    rename: 'Rename',
    renamed: 'Renamed the position.',
    showBanners: 'Show banners',
    showTrash: 'Open the trash',
    slug: 'Slug',
    slugError: 'Use only small letters, numbers, and hyphens (-).',
    slugHelp:
      'What the site calls this position in the public API. Small letters, numbers, and hyphens. It cannot be changed later.',
    slugPlaceholder: 'Such as: main-bottom',
    slugTaken: 'This slug is taken. Enter another one.',
    title: 'Positions',
  },
  preview: 'Preview',
  saved: { options: 'the days or the position' },
  settings: 'Banner settings',
  source: (owner) => `The ${owner} images or link changed`,
}

const words = (locale: Locale) => ({
  ...shownText(locale, BANNER),
  ...{ en, ko }[locale],
})
export type BannersText = ReturnType<typeof words>
export const bannersText: (locale: Locale) => BannersText = words
