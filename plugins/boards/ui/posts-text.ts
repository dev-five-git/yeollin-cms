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
    empty: 'No posts yet',
    makeBoard: 'New board',
    noBoards: 'No boards yet',
    noCategory: 'No category',
    number: 'Number',
    pinned: 'Pinned',
    publishedAt: 'Published',
    search: 'Search by title',
    settings: 'Board settings',
    statuses: {
      draft: 'Draft',
      published: 'Published',
      unpublished: 'Unpublished',
    },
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
    empty: '아직 쓴 글이 없습니다',
    makeBoard: '게시판 만들기',
    noBoards: '아직 만든 게시판이 없습니다',
    noCategory: '분류 없음',
    number: '번호',
    pinned: '고정',
    publishedAt: '게시일',
    search: '제목으로 검색',
    settings: '게시판 설정',
    statuses: { draft: '초안', published: '게시', unpublished: '내림' },
    unpublishNote:
      '사이트에서 바로 보이지 않습니다. 쓴 내용은 남아 다시 게시할 수 있습니다.',
    unpublishTitle: (count: number) =>
      count === 1 ? '게시를 내릴까요?' : `글 ${count}건의 게시를 내릴까요?`,
  },
}

export const postsText = (locale: Locale) => ({
  ...TEXT[locale],
  /** Words that posts share with pages. */
  shared: contentText(locale, locale === 'ko' ? '글' : 'the posts'),
})
