import type { Locale } from '@/lib/locale'
import { asObject } from '@/lib/particles'

const TEXT = {
  en: {
    add: 'Add memo',
    cancel: 'Cancel',
    check: (count: number) => `Check what you have entered (${count})`,
    content: 'Content',
    contentMissing: 'Enter the content.',
    delete: 'Delete',
    deleted: 'Deleted.',
    deleteFailed: 'Could not delete the memo. Try again in a moment.',
    deleteOf: (title: string) => `Delete ${title}`,
    deleteTitle: (title: string) => `Delete ${title}?`,
    edit: 'Edit memo',
    empty: 'There are no memos yet',
    gone: 'Someone has deleted this memo.',
    label: 'Memos',
    save: 'Save',
    saved: 'Saved.',
    saveFailed: 'Could not save. Try again in a moment.',
    title: 'Memos',
    titleField: 'Title',
    titleMissing: 'Enter a title.',
    total: (count: number) => `${count.toLocaleString()} total`,
    undone: 'This cannot be undone.',
    updated: 'Last changed',
  },
  ko: {
    add: '메모 추가',
    cancel: '취소',
    check: (count: number) => `입력 내용을 확인하세요 (${count}개)`,
    content: '내용',
    contentMissing: '내용을 입력하세요.',
    delete: '삭제',
    deleted: '삭제했습니다.',
    deleteFailed: '메모를 삭제하지 못했습니다. 잠시 뒤 다시 시도하세요.',
    deleteOf: (title: string) => `${title} 삭제`,
    // The particle depends on how the title ends.
    deleteTitle: (title: string) => `${asObject(title)} 삭제할까요?`,
    edit: '메모 수정',
    empty: '아직 추가한 메모가 없습니다',
    gone: '다른 관리자가 삭제한 메모입니다.',
    label: '메모 목록',
    save: '저장',
    saved: '저장했습니다.',
    saveFailed: '저장하지 못했습니다. 잠시 뒤 다시 시도하세요.',
    title: '메모',
    titleField: '제목',
    titleMissing: '제목을 입력하세요.',
    total: (count: number) => `총 ${count.toLocaleString()}개`,
    undone: '삭제하면 되돌릴 수 없습니다.',
    updated: '수정일',
  },
}

export const memosText = (locale: Locale) => TEXT[locale]
export type MemosText = ReturnType<typeof memosText>
