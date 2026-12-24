import type { Locale } from '@/lib/locale'

const ko = {
  actions: '할 일',
  add: '배너 등록',
  alt: {
    error: '대체 텍스트를 입력하세요.',
    help: '이미지를 볼 수 없는 사람에게 화면 낭독기가 읽어 주는 글입니다. 미디어에 적어 둔 대체 텍스트가 있으면 미리 채워집니다.',
    helpIn: (language: string) =>
      `이미지를 볼 수 없는 사람에게 화면 낭독기가 읽어 주는 글입니다. ${language}로 쓰세요.`,
    label: '대체 텍스트',
    placeholder: '이미지를 설명하세요',
    replaced:
      '이미지를 바꿨습니다. 대체 텍스트가 새 이미지와 맞는지 확인하세요.',
    warning:
      '대체 텍스트가 비어 있어 화면 낭독기가 이 이미지를 건너뜁니다. 이대로 저장할 수 있습니다.',
  },
  back: '배너 목록으로',
  banner: '배너',
  cancel: '취소',
  clear: '조건 지우기',
  close: '닫기',
  delete: '삭제',
  deleted: '삭제했습니다.',
  deleteFailed: '삭제하지 못했습니다. 다시 시도하세요.',
  deleteShown: '사이트에서도 바로 사라집니다.',
  deleteTitle: '배너를 삭제할까요?',
  empty: '이 위치에 등록한 배너가 없습니다',
  failed: '배너를 불러오지 못했습니다',
  images: {
    change: '바꾸기',
    error: 'PC 화면이나 모바일 화면 이미지 중 하나는 고르세요.',
    help: '하나만 올려도 됩니다. 하나만 올리면 다른 화면에서는 그 이미지를 가운데 기준으로 잘라 씁니다.',
    helpIn: (owner: string, language: string) =>
      `${owner} 이미지를 미리 넣었습니다. ${language} 이미지가 따로 있으면 바꾸세요.`,
    missing: '아직 고른 이미지가 없습니다',
    mobile: '모바일 화면',
    mobileMissing: '비워 두면 PC 이미지를 잘라 씁니다',
    pick: '이미지 고르기',
    remove: '빼기',
    title: '이미지',
    wide: 'PC 화면',
    wideMissing: '비워 두면 모바일 이미지를 잘라 씁니다',
  },
  languages: '언어별 작성',
  link: {
    error: '/로 시작하는 주소나 https://로 시작하는 주소를 입력하세요.',
    label: '연결 주소',
    newWindow: '새 창으로 열기',
    placeholder: '예: /news/festival-2026 또는 https://…',
    title: '링크',
  },
  menuOf: (name: string) => `${name} 할 일`,
  more: '더 보기',
  name: {
    error: '배너 이름을 입력하세요.',
    help: '관리용 이름입니다. 사이트에는 보이지 않습니다.',
    label: '배너 이름',
    placeholder: '예: 시민 문화 축제',
  },
  new: '새 배너',
  none: '조건에 맞는 배너가 없습니다',
  notices: {
    over: (day: string) =>
      `노출 기간이 끝나 사이트에 보이지 않습니다 · ${day}까지`,
    overNote: '끝나는 날을 늘리거나 비우고 저장하면 다시 보입니다.',
    restored: (time: string, who: string) =>
      `휴지통에서 복원한 배너라 사이트에 보이지 않습니다 · ${time} ${who}`,
    stopped: (time: string, who: string) =>
      `노출을 끝낸 배너라 사이트에 보이지 않습니다 · ${time} ${who}`,
    stoppedNote:
      '[다시 노출]을 누르면 정해 둔 기간 동안 다시 보입니다. 날짜만 고쳐서는 보이지 않습니다.',
    stoppedOver: (day: string) =>
      `노출을 끝냈고 기간도 지난 배너입니다 · ${day}까지`,
    stoppedOverNote:
      '끝나는 날을 늘리거나 비우고 저장한 뒤 [다시 노출]을 눌러야 사이트에 보입니다.',
  },
  order: { down: '아래로 옮기기', label: '순서', up: '위로 옮기기' },
  period: {
    end: '끝나는 날',
    error: '끝나는 날이 시작하는 날보다 빠릅니다.',
    label: '노출 기간',
    now: '저장하면 바로 사이트에 보입니다.',
    past: '이미 지난 날입니다. 끝나는 날을 늘리거나 비우세요.',
    start: '시작하는 날',
    stays: '계속',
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
  retry: '다시 시도',
  save: '저장',
  saveAndShow: {
    confirm: '저장하고 다시 노출',
    done: {
      now: '저장하고 다시 노출했습니다.',
      planned: '저장했습니다. 시작하는 날부터 사이트에 보입니다.',
    },
    planned: '저장하면 시작하는 날부터 사이트에 보입니다.',
    title: '저장하고 다시 노출할까요?',
    unsaved: '고친 내용을 아직 저장하지 않았습니다.',
  },
  saveFailed: '저장하지 못했습니다. 다시 시도하세요.',
  settings: '배너 설정',
  showAgain: '다시 노출',
  showAgainFailed: '다시 노출하지 못했습니다. 다시 시도하세요.',
  shownAgain: {
    now: '다시 노출했습니다.',
    planned: '시작하는 날부터 사이트에 보입니다.',
  },
  showing: {
    all: '노출 상태 전체',
    ended: '종료',
    label: '노출 상태',
    planned: '예정',
    shown: '노출 중',
  },
  showingSettings: {
    help: (owner: string) =>
      `모든 언어가 함께 씁니다. ${owner} 탭에서 바꿀 수 있습니다.`,
    title: '노출 설정',
  },
  source: {
    note: (time: string) =>
      `${time}에 바뀐 내용에 맞춰 고치고 저장하세요. 고칠 것이 없으면 그대로 저장하면 됩니다.`,
    title: (owner: string) => `${owner} 이미지나 링크가 바뀌었습니다`,
  },
  status: '상태',
  stop: '노출 끝내기',
  stopFailed: '노출을 끝내지 못했습니다. 다시 시도하세요.',
  stopped: '노출을 끝냈습니다.',
  stopText:
    '이 배너가 사이트에서 바로 사라집니다. 정해 둔 기간은 그대로 남아 [다시 노출]로 되돌릴 수 있습니다.',
  stopTitle: '노출을 끝낼까요?',
  title: '배너',
  total: (count: number) => `총 ${count}개`,
  translation: {
    complete: '번역 완료',
    help: '체크한 번역만 사이트에 나갑니다. 저장하면 적용됩니다.',
    locked:
      '대체 텍스트를 쓰면 체크할 수 있습니다. 체크한 번역만 사이트에 나갑니다.',
    lockedImage:
      '이미지를 고르면 체크할 수 있습니다. 체크한 번역만 사이트에 나갑니다.',
    title: (language: string) => `${language} 번역`,
  },
}

const en: typeof ko = {
  actions: 'Actions',
  add: 'Add banner',
  alt: {
    error: 'Enter the alternative text.',
    help: 'Screen readers read this to people who cannot see the image. It starts with the text in the media library, if there is one.',
    helpIn: (language) =>
      `Screen readers read this to people who cannot see the image. Write it in ${language}.`,
    label: 'Alternative text',
    placeholder: 'Describe the image',
    replaced:
      'You changed the image. Check that the alternative text fits the new one.',
    warning:
      'Without an alternative text, screen readers skip this image. You can save it like this.',
  },
  back: 'To the banners',
  banner: 'Banner',
  cancel: 'Cancel',
  clear: 'Clear filter',
  close: 'Close',
  delete: 'Delete',
  deleted: 'Deleted.',
  deleteFailed: 'Could not delete. Try again.',
  deleteShown: 'The site stops showing it at once.',
  deleteTitle: 'Delete this banner?',
  empty: 'No banners in this position',
  failed: 'Could not load the banners',
  images: {
    change: 'Change',
    error: 'Choose an image for wide screens or for phones.',
    help: 'One is enough. The other screens then show it cut around its middle.',
    helpIn: (owner, language) =>
      `The ${owner} images are filled in. Change them if there are others in ${language}.`,
    missing: 'No image chosen yet',
    mobile: 'Phones',
    mobileMissing: 'Phones show the wide image, cut to fit',
    pick: 'Choose image',
    remove: 'Remove',
    title: 'Images',
    wide: 'Wide screens',
    wideMissing: 'Wide screens show the phone image, cut to fit',
  },
  languages: 'Languages',
  link: {
    error: 'Enter an address that starts with / or https://.',
    label: 'Address',
    newWindow: 'Open in a new window',
    placeholder: 'Such as: /news/festival-2026 or https://…',
    title: 'Link',
  },
  menuOf: (name) => `Actions for ${name}`,
  more: 'More actions',
  name: {
    error: 'Enter a name for the banner.',
    help: 'For administrators. The site does not show it.',
    label: 'Banner name',
    placeholder: 'Such as: Culture festival',
  },
  new: 'New banner',
  none: 'No banners match',
  notices: {
    over: (day) => `Not on the site since its last day is over · until ${day}`,
    overNote: 'Choose a later last day, or none, and save to show it again.',
    restored: (time, who) =>
      `Not on the site since it came back from the trash · ${time} ${who}`,
    stopped: (time, who) =>
      `Not on the site since someone stopped it · ${time} ${who}`,
    stoppedNote:
      '"Show again" brings it back for the days it has. Changing the days alone does not.',
    stoppedOver: (day) => `Stopped, and its last day is over · until ${day}`,
    stoppedOverNote:
      'Choose a later last day, or none, save, and then press "Show again".',
  },
  order: { down: 'Move down', label: 'Order', up: 'Move up' },
  period: {
    end: 'Last day',
    error: 'The last day is before the first one.',
    label: 'Days on the site',
    now: 'The site shows it as soon as you save.',
    past: 'This day is over. Choose a later last day, or none.',
    start: 'First day',
    stays: 'No end',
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
  retry: 'Try again',
  save: 'Save',
  saveAndShow: {
    confirm: 'Save and show again',
    done: {
      now: 'Saved and showing it again.',
      planned: 'Saved. The site shows it from its first day.',
    },
    planned: 'Once you save, the site shows it from its first day.',
    title: 'Save and show it again?',
    unsaved: 'Your changes are not saved yet.',
  },
  saveFailed: 'Could not save. Try again.',
  settings: 'Banner settings',
  showAgain: 'Show again',
  showAgainFailed: 'Could not show it again. Try again.',
  shownAgain: {
    now: 'Showing it again.',
    planned: 'The site shows it from its first day.',
  },
  showing: {
    all: 'All states',
    ended: 'Ended',
    label: 'State',
    planned: 'Planned',
    shown: 'On the site',
  },
  showingSettings: {
    help: (owner) =>
      `Every language uses these. They can be changed in the ${owner} tab.`,
    title: 'On the site',
  },
  source: {
    note: (time) =>
      `Match it to the change made at ${time} and save. If there is nothing to change, just save.`,
    title: (owner) => `The ${owner} images or link changed`,
  },
  status: 'State',
  stop: 'Stop showing',
  stopFailed: 'Could not stop it. Try again.',
  stopped: 'Stopped showing it.',
  stopText:
    'The site stops showing this banner at once. It keeps its days, so "Show again" can bring it back.',
  stopTitle: 'Stop showing it?',
  title: 'Banners',
  total: (count) => `${count} in all`,
  translation: {
    complete: 'Translation complete',
    help: 'Only checked translations are on the site. It applies once you save.',
    locked:
      'Can be checked once the alternative text is written. Only checked translations are on the site.',
    lockedImage:
      'Can be checked once there is an image. Only checked translations are on the site.',
    title: (language) => `${language} translation`,
  },
}

export type BannersText = typeof ko
export const bannersText = (locale: Locale): BannersText => ({ en, ko })[locale]
