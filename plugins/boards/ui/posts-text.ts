import { contentText } from '@/components/content/list-words'
import type { Locale } from '@/lib/locale'

const TEXT = {
  en: {
    add: 'New post',
    allCategories: 'All categories',
    allStatuses: 'All statuses',
    author: 'Author',
    boards: 'Boards',
    category: 'Category',
    editor: {
      unpublishNote: 'The site stops showing it at once.',
      unpublishNote2: 'What is written stays, so it can be published again.',
    },
    empty: 'No posts yet',
    makeBoard: 'New board',
    noBoards: 'No boards yet',
    noCategory: 'No category',
    notPinned: 'Not pinned',
    number: 'Number',
    pinned: 'Pinned',
    pinning: 'Pin',
    pinToTop: 'Keep at the top of the list',
    publication: 'Publication',
    publishedAt: 'Published',
    savedAt: 'Last saved',
    saveDraft: 'Save draft',
    search: 'Search by title',
    settings: 'Board settings',
    statuses: {
      draft: 'Draft',
      published: 'Published',
      unpublished: 'Unpublished',
    },
    thing: 'post',
    unpublishNote:
      'The site stops showing them at once. What is written stays, so they can be published again.',
    unpublishTitle: (count: number) =>
      count === 1 ? 'Unpublish the post?' : `Unpublish ${count} posts?`,
  },
  ko: {
    add: '글쓰기',
    allCategories: '분류 전체',
    allStatuses: '상태 전체',
    author: '작성자',
    boards: '게시판',
    category: '분류',
    editor: {
      unpublishNote: '사이트에서 바로 보이지 않습니다.',
      unpublishNote2: '쓴 내용은 남아 다시 게시할 수 있습니다.',
    },
    empty: '아직 쓴 글이 없습니다',
    makeBoard: '게시판 만들기',
    noBoards: '아직 만든 게시판이 없습니다',
    noCategory: '분류 없음',
    notPinned: '고정 안 함',
    number: '번호',
    pinned: '고정',
    pinning: '상단 고정',
    pinToTop: '목록 맨 위에 고정',
    publication: '게시',
    publishedAt: '게시일',
    savedAt: '마지막 저장',
    saveDraft: '초안 저장',
    search: '제목으로 검색',
    settings: '게시판 설정',
    statuses: { draft: '초안', published: '게시', unpublished: '내림' },
    thing: '글',
    unpublishNote:
      '사이트에서 바로 보이지 않습니다. 쓴 내용은 남아 다시 게시할 수 있습니다.',
    unpublishTitle: (count: number) =>
      count === 1 ? '게시를 내릴까요?' : `글 ${count}건의 게시를 내릴까요?`,
  },
}

/** Of the badges. */
export const STATUS_TONES = {
  draft: 'neutral',
  published: 'success',
  unpublished: 'neutral',
} as const

export const postsText = (locale: Locale) => ({
  ...TEXT[locale],
  /** Words that posts share with pages. */
  shared: contentText(locale, locale === 'ko' ? '글' : 'the posts'),
})
