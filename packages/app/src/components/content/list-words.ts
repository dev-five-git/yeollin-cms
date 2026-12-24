import { ImagePicker } from '@/lib/images'
import type { Locale } from '@/lib/locale'

/** What an entry cannot be published without. */
const NEEDED = ImagePicker
  ? {
      en: 'title, body, and alternative text',
      ko: '제목, 본문, 대체 텍스트를',
    }
  : { en: 'title and body', ko: '제목과 본문을' }

/** Picks the particle that fits the last sound of a Korean word. */
export const particle = (word: string, closed: string, open: string) => {
  const code = word.charCodeAt(word.length - 1) - 0xac00
  return word + (code >= 0 && code < 11172 && code % 28 > 0 ? closed : open)
}

/** `name` is the collection, such as 페이지. */
export function contentText(locale: Locale, name: string) {
  if (locale === 'en') {
    return {
      add: 'New draft',
      allLanguages: 'All languages',
      allStatuses: 'All statuses',
      cancel: 'Cancel',
      check: (left: number, language: string) =>
        `Check the ${language} ${NEEDED.en} of ${left}.`,
      columns: {
        editor: 'Edited by',
        languages: 'Languages',
        slug: 'Slug',
        status: 'Status',
        title: 'Title',
        updated: 'Updated',
      },
      delete: 'Delete',
      deleteAll: ' Translations and old slugs are deleted too.',
      deleteLive: (count: number) =>
        ` The site stops showing the ${count} published.`,
      deleteMany: (count: number) => `Delete ${count} from ${name}?`,
      deleteLiveOne: ' The site stops showing it at once.',
      deleteOne: 'Delete this entry?',
      deleted: (count: number) => `Deleted ${count}.`,
      deleteRow: (title: string) => `Delete ${title}`,
      download: 'Download Excel',
      downloadFailed: 'Could not create the Excel file.',
      editedBy: (person: string) => `Edited by ${person}`,
      empty: `Nothing in ${name} yet`,
      failed: {
        delete: (count: number) => `Could not delete ${count}. Try again.`,
        publish: (count: number) => `Could not publish ${count}. Try again.`,
        unpublish: (count: number) =>
          `Could not unpublish ${count}. Try again.`,
      },
      incomplete: (language: string) => `${language} incomplete`,
      language: 'Language',
      menu: 'More actions',
      more: (count: number) => `and ${count} more`,
      partly: (done: number, left: number, language: string) =>
        `Published ${done}. Check the ${language} ${NEEDED.en} of ${left}.`,
      publish: 'Publish',
      published: (count: number) => `Published ${count}.`,
      refused: (count: number, language: string) =>
        `Could not publish ${count}. Check the ${language} ${NEEDED.en}.`,
      search: 'Search by title or slug',
      states: {
        complete: 'complete',
        draft: 'in progress',
        missing: 'not written',
        outdated: 'original changed',
      },
      statuses: { draft: 'Draft', published: 'Published' },
      unpublish: 'Unpublish',
      unpublishConfirm: 'Unpublish',
      unpublishDrafts: (count: number) =>
        ` The ${count} selected drafts stay as they are.`,
      unpublishNote:
        'The site stops showing them at once. They stay as drafts and can be published again.',
      unpublishTitle: 'Unpublish?',
      unpublished: (count: number) => `Unpublished ${count}.`,
      untitled: '(Untitled)',
    }
  }
  return {
    add: '새 초안',
    allLanguages: '언어 전체',
    allStatuses: '전체 상태',
    cancel: '취소',
    check: (left: number, language: string) =>
      `${left}건은 ${language} ${NEEDED.ko} 확인하세요.`,
    columns: {
      editor: '수정한 사람',
      languages: '언어별 작성',
      slug: '주소 이름',
      status: '상태',
      title: '제목',
      updated: '수정일',
    },
    delete: '삭제',
    deleteAll: ' 번역과 옛 주소도 함께 지워집니다.',
    deleteLive: (count: number) =>
      ` 게시 중인 ${count}개는 사이트에서도 바로 사라집니다.`,
    deleteMany: (count: number) => `${name} ${count}개를 삭제할까요?`,
    deleteLiveOne: ' 사이트에서도 바로 사라집니다.',
    deleteOne: `${particle(name, '을', '를')} 삭제할까요?`,
    deleted: (count: number) => `${count}건을 삭제했습니다.`,
    deleteRow: (title: string) => `${title} 삭제`,
    download: '엑셀 내려받기',
    downloadFailed: '엑셀 파일을 만들지 못했습니다.',
    editedBy: (person: string) => `수정한 사람 ${person}`,
    empty: `아직 만든 ${particle(name, '이', '가')} 없습니다`,
    failed: {
      delete: (count: number) =>
        `${count}건을 삭제하지 못했습니다. 다시 시도하세요.`,
      publish: (count: number) =>
        `${count}건을 게시하지 못했습니다. 다시 시도하세요.`,
      unpublish: (count: number) =>
        `${count}건의 게시를 내리지 못했습니다. 다시 시도하세요.`,
    },
    incomplete: (language: string) => `${language} 미완료`,
    language: '언어',
    menu: '더 보기',
    more: (count: number) => `외 ${count}개`,
    partly: (done: number, left: number, language: string) =>
      `${done}건을 게시했습니다. ${left}건은 ${language} ${NEEDED.ko} 확인하세요.`,
    publish: '게시',
    published: (count: number) => `${count}건을 게시했습니다.`,
    refused: (count: number, language: string) =>
      `${count}건을 게시하지 못했습니다. ${language} ${NEEDED.ko} 확인하세요.`,
    search: '제목·주소 이름으로 검색',
    states: {
      complete: '완료',
      draft: '작성 중',
      missing: '미작성',
      outdated: '원문 바뀜',
    },
    statuses: { draft: '초안', published: '게시' },
    unpublish: '게시 내림',
    unpublishConfirm: '게시 내리기',
    unpublishDrafts: (count: number) =>
      ` 함께 고른 초안 ${count}개는 그대로 둡니다.`,
    unpublishNote:
      '사이트에서 바로 보이지 않습니다. 쓴 내용은 초안으로 남아 다시 게시할 수 있습니다.',
    unpublishTitle: '게시를 내릴까요?',
    unpublished: (count: number) => `${count}건의 게시를 내렸습니다.`,
    untitled: '(제목 없음)',
  }
}

export type ContentText = ReturnType<typeof contentText>
