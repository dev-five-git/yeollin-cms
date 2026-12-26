import { particle } from '@/components/content/list-words'
import type { Locale } from '@/lib/locale'
import { asObject } from '@/lib/particles'

const koOf = (noun: string) => ({
  actions: '할 일',
  add: `${noun} 등록`,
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
  languages: '언어별 작성',
  menuOf: (name: string) => `${name} 할 일`,
  more: '더 보기',
  new: `새 ${noun}`,
  none: `조건에 맞는 ${particle(noun, '이', '가')} 없습니다`,
  noun,
  order: { down: '아래로 옮기기', label: '순서', up: '위로 옮기기' },
  retry: '다시 시도',
  save: '저장',
  saveFailed: '저장하지 못했습니다. 다시 시도하세요.',
  sourceNote: (time: string) =>
    `${time}에 바뀐 내용에 맞춰 고치고 저장하세요. 고칠 것이 없으면 그대로 저장하면 됩니다.`,
  title: noun,
  total: (count: number) => `총 ${count.toLocaleString()}개`,
  translation: {
    complete: '번역 완료',
    help: '체크한 번역만 사이트에 나갑니다. 저장하면 적용됩니다.',
    title: (language: string) => `${language} 번역`,
  },
  /** In sentences about what someone else has changed. */
  saved: { options: '설정' },
})

const enOf = (noun: string): ReturnType<typeof koOf> => ({
  actions: 'Actions',
  add: `Add ${noun}`,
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
  languages: 'Languages',
  menuOf: (name) => `Actions for ${name}`,
  more: 'More actions',
  new: `New ${noun}`,
  none: `No ${noun}s match`,
  noun: noun[0].toUpperCase() + noun.slice(1),
  order: { down: 'Move down', label: 'Order', up: 'Move up' },
  retry: 'Try again',
  save: 'Save',
  saveFailed: 'Could not save. Try again.',
  sourceNote: (time) =>
    `Match it to the change made at ${time} and save. If there is nothing to change, just save.`,
  title: `${noun[0].toUpperCase()}${noun.slice(1)}s`,
  total: (count) => `${count.toLocaleString()} in all`,
  translation: {
    complete: 'Translation complete',
    help: 'Only checked translations are on the site. It applies once you save.',
    title: (language) => `${language} translation`,
  },
  saved: { options: 'the settings' },
})

export type EntryText = ReturnType<typeof koOf>
/** Words for something that people write in every language, such as a banner. */
export const entryText = (
  locale: Locale,
  noun: Record<Locale, string>,
): EntryText => (locale === 'ko' ? koOf(noun.ko) : enOf(noun.en))
