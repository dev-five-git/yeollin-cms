import type { Locale } from '@/lib/locale'
import { asObject } from '@/lib/particles'

const TEXT = {
  en: {
    cancel: 'Cancel',
    chooseSlug: 'restore them one by one to choose another slug',
    close: 'Close',
    columns: {
      actions: 'Actions',
      deletedAt: 'Deleted',
      deletedBy: 'Deleted by',
      expires: 'Gone for good',
      kind: 'Kind',
      name: 'Name',
    },
    daysLeft: (days: number) =>
      days === 0 ? 'Today' : `${days} ${days === 1 ? 'day' : 'days'} left`,
    allKinds: 'Every kind',
    empty: 'The trash is empty',
    gone: 'Someone else restored it or deleted it for good.',
    more: (count: number) => `and ${count} more`,
    note: 'What is deleted stays here for 30 days and is then gone for good. If you were told that deleting cannot be undone, it is not here.',
    partly: (done: number, left: number, blocked: boolean) =>
      `${done > 0 ? `Restored ${done}. ` : ''}${left} could not be restored${blocked ? '' : ' because the slug is taken'}.`,
    purge: 'Delete for good',
    purged: (count: number) => `Deleted ${count} for good.`,
    purgeFailed: 'Could not delete for good. Try again.',
    purgeNote: 'This cannot be undone.',
    purgeRow: (name: string) => `Delete ${name} for good`,
    purgeTitle: (count: number) =>
      count === 1 ? 'Delete it for good?' : `Delete ${count} items for good?`,
    restore: 'Restore',
    restored: (count: number) => `Restored ${count}.`,
    restoredOne: (name: string, _kind: string, draft: boolean) =>
      draft ? `Restored ${name} as a draft.` : `Restored ${name}.`,
    restoreFailed: 'Could not restore. Try again.',
    restoreRow: (name: string) => `Restore ${name}`,
    search: 'Search by name',
    selectRow: (name: string) => `Select ${name}`,
    slug: 'New slug',
    slugConfirm: 'Change and restore',
    slugError: 'Use only small letters, numbers, and hyphens (-).',
    slugHelp: 'Only small letters, numbers, and hyphens (-).',
    slugNote: (slug: string) =>
      `Another page uses the slug '${slug}'. With a new one, this comes back as a draft.`,
    slugTaken: 'This slug is taken. Enter another one.',
    slugTitle: 'It needs another slug to come back',
    title: 'Trash',
    untitled: '(Untitled)',
  },
  ko: {
    cancel: '취소',
    chooseSlug: '하나씩 복원해 새 주소 이름을 정하세요',
    close: '닫기',
    columns: {
      actions: '작업',
      deletedAt: '지운 일시',
      deletedBy: '지운 사람',
      expires: '영구 삭제 예정일',
      kind: '종류',
      name: '이름',
    },
    daysLeft: (days: number) => (days === 0 ? '오늘' : `D-${days}`),
    allKinds: '종류 전체',
    empty: '휴지통이 비어 있습니다',
    gone: '다른 관리자가 먼저 복원하거나 영구 삭제했습니다.',
    more: (count: number) => `외 ${count}개`,
    note: '지운 항목은 30일 뒤 영구 삭제됩니다. 지울 때 되돌릴 수 없다고 안내한 항목은 여기에 없습니다.',
    partly: (done: number, left: number, blocked: boolean) =>
      `${done > 0 ? `${done}건을 복원했습니다. ` : ''}${left}건은 ${blocked ? '' : '주소 이름이 겹쳐 '}복원하지 못했습니다.`,
    purge: '영구 삭제',
    purged: (count: number) => `${count}건을 영구 삭제했습니다.`,
    purgeFailed: '영구 삭제하지 못했습니다. 다시 시도하세요.',
    purgeNote: '영구 삭제하면 되돌릴 수 없습니다.',
    purgeRow: (name: string) => `${name} 영구 삭제`,
    purgeTitle: (count: number) =>
      count === 1 ? '영구 삭제할까요?' : `${count}개를 영구 삭제할까요?`,
    restore: '복원',
    restored: (count: number) => `${count}건을 복원했습니다.`,
    restoredOne: (name: string, kind: string, draft: boolean) =>
      `${name} ${asObject(kind)} ${draft ? '초안으로 ' : ''}복원했습니다.`,
    restoreFailed: '복원하지 못했습니다. 다시 시도하세요.',
    restoreRow: (name: string) => `${name} 복원`,
    search: '이름으로 검색',
    selectRow: (name: string) => `${name} 선택`,
    slug: '새 주소 이름',
    slugConfirm: '바꾸고 복원',
    slugError: '영문 소문자·숫자·하이픈(-)만 쓸 수 있습니다.',
    slugHelp: '영문 소문자·숫자·하이픈(-)만 쓸 수 있습니다.',
    slugNote: (slug: string) =>
      `'${slug}' 주소 이름을 다른 페이지가 쓰고 있습니다. 새 주소 이름으로 복원하면 초안으로 돌아옵니다.`,
    slugTaken: '이미 쓰고 있는 주소 이름입니다. 다른 이름을 입력하세요.',
    slugTitle: '주소 이름을 바꿔야 복원할 수 있습니다',
    title: '휴지통',
    untitled: '(제목 없음)',
  },
}

export type TrashText = (typeof TEXT)['ko']

export const trashText = (locale: Locale): TrashText => TEXT[locale]
