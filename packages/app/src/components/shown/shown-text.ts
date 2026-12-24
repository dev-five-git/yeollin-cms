import { particle } from '@/components/content/list-words'
import type { Locale } from '@/lib/locale'
import { asObject } from '@/lib/particles'

const koOf = (noun: string) => ({
  actions: '할 일',
  add: `${noun} 등록`,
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
  back: `${noun} 목록으로`,
  cancel: '취소',
  clear: '조건 지우기',
  close: '닫기',
  delete: '삭제',
  deleted: '삭제했습니다.',
  deleteFailed: '삭제하지 못했습니다. 다시 시도하세요.',
  deleteShown: '사이트에서도 바로 사라집니다.',
  deleteTitle: `${asObject(noun)} 삭제할까요?`,
  failed: `${asObject(noun)} 불러오지 못했습니다`,
  image: {
    change: '바꾸기',
    helpIn: (owner: string, language: string) =>
      `${owner} 이미지를 미리 넣었습니다. ${language} 이미지가 따로 있으면 바꾸세요.`,
    missing: '아직 고른 이미지가 없습니다',
    pick: '이미지 고르기',
    remove: '빼기',
  },
  languages: '언어별 작성',
  link: {
    error: '/로 시작하는 주소나 https://로 시작하는 주소를 입력하세요.',
    label: '연결 주소',
    newWindow: '새 창으로 열기',
  },
  menuOf: (name: string) => `${name} 할 일`,
  more: '더 보기',
  new: `새 ${noun}`,
  none: `조건에 맞는 ${particle(noun, '이', '가')} 없습니다`,
  notices: {
    over: (day: string) =>
      `노출 기간이 끝나 사이트에 보이지 않습니다 · ${day}까지`,
    overNote: '끝나는 날을 늘리거나 비우고 저장하면 다시 보입니다.',
    restored: (time: string, who: string) =>
      `휴지통에서 복원한 ${particle(noun, '이', '')}라 사이트에 보이지 않습니다 · ${time} ${who}`,
    stopped: (time: string, who: string) =>
      `노출을 끝낸 ${particle(noun, '이', '')}라 사이트에 보이지 않습니다 · ${time} ${who}`,
    stoppedNote:
      '[다시 노출]을 누르면 정해 둔 기간 동안 다시 보입니다. 날짜만 고쳐서는 보이지 않습니다.',
    stoppedOver: (day: string) =>
      `노출을 끝냈고 기간도 지난 ${noun}입니다 · ${day}까지`,
    stoppedOverNote:
      '끝나는 날을 늘리거나 비우고 저장한 뒤 [다시 노출]을 눌러야 사이트에 보입니다.',
  },
  noun,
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
  /** In sentences about what someone else has changed. */
  saved: { options: '노출 설정' },
  showAgain: '다시 노출',
  showAgainFailed: '다시 노출하지 못했습니다. 다시 시도하세요.',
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
  shownAgain: {
    now: '다시 노출했습니다.',
    planned: '시작하는 날부터 사이트에 보입니다.',
  },
  sourceNote: (time: string) =>
    `${time}에 바뀐 내용에 맞춰 고치고 저장하세요. 고칠 것이 없으면 그대로 저장하면 됩니다.`,
  status: '상태',
  stop: '노출 끝내기',
  stopFailed: '노출을 끝내지 못했습니다. 다시 시도하세요.',
  stopped: '노출을 끝냈습니다.',
  stopText: `이 ${particle(noun, '이', '가')} 사이트에서 바로 사라집니다. 정해 둔 기간은 그대로 남아 [다시 노출]로 되돌릴 수 있습니다.`,
  stopTitle: '노출을 끝낼까요?',
  title: noun,
  total: (count: number) => `총 ${count}개`,
  translation: {
    complete: '번역 완료',
    help: '체크한 번역만 사이트에 나갑니다. 저장하면 적용됩니다.',
    title: (language: string) => `${language} 번역`,
  },
})

const enOf = (noun: string): ReturnType<typeof koOf> => ({
  actions: 'Actions',
  add: `Add ${noun}`,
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
  back: `To the ${noun}s`,
  cancel: 'Cancel',
  clear: 'Clear filter',
  close: 'Close',
  delete: 'Delete',
  deleted: 'Deleted.',
  deleteFailed: 'Could not delete. Try again.',
  deleteShown: 'The site stops showing it at once.',
  deleteTitle: `Delete this ${noun}?`,
  failed: `Could not load the ${noun}s`,
  image: {
    change: 'Change',
    helpIn: (owner, language) =>
      `The ${owner} image is filled in. Change it if there is another one in ${language}.`,
    missing: 'No image chosen yet',
    pick: 'Choose image',
    remove: 'Remove',
  },
  languages: 'Languages',
  link: {
    error: 'Enter an address that starts with / or https://.',
    label: 'Address',
    newWindow: 'Open in a new window',
  },
  menuOf: (name) => `Actions for ${name}`,
  more: 'More actions',
  new: `New ${noun}`,
  none: `No ${noun}s match`,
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
  noun: noun[0].toUpperCase() + noun.slice(1),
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
  saved: { options: 'the days' },
  showAgain: 'Show again',
  showAgainFailed: 'Could not show it again. Try again.',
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
  shownAgain: {
    now: 'Showing it again.',
    planned: 'The site shows it from its first day.',
  },
  sourceNote: (time) =>
    `Match it to the change made at ${time} and save. If there is nothing to change, just save.`,
  status: 'State',
  stop: 'Stop showing',
  stopFailed: 'Could not stop it. Try again.',
  stopped: 'Stopped showing it.',
  stopText: `The site stops showing this ${noun} at once. It keeps its days, so "Show again" can bring it back.`,
  stopTitle: 'Stop showing it?',
  title: `${noun[0].toUpperCase()}${noun.slice(1)}s`,
  total: (count) => `${count} in all`,
  translation: {
    complete: 'Translation complete',
    help: 'Only checked translations are on the site. It applies once you save.',
    title: (language) => `${language} translation`,
  },
})

export type ShownText = ReturnType<typeof koOf>
/** Words for something that a site shows for some days, such as a banner. */
export const shownText = (
  locale: Locale,
  noun: Record<Locale, string>,
): ShownText => (locale === 'ko' ? koOf(noun.ko) : enOf(noun.en))
