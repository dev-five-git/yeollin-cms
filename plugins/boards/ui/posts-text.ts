import { type ContentText, contentText } from '@/components/content/list-words'
import type { Locale } from '@/lib/locale'

const TEXT = {
  en: {
    add: 'New post',
    allCategories: 'All categories',
    allStatuses: 'All statuses',
    atOnce: 'Publish at once',
    author: 'Author',
    boards: 'Boards',
    cancelPlan: {
      cancel: 'Close',
      unpublish: 'Cancel schedule',
      unpublished: 'Cancelled the schedule.',
      unpublishNote2: 'It stays as a draft.',
      unpublishTitle: 'Cancel the schedule?',
    },
    category: 'Category',
    day: 'Day',
    editor: {
      unpublishNote: 'The site stops showing it at once.',
      unpublishNote2: 'What is written stays, so it can be published again.',
    },
    effects: {
      deletePlanned: (count: number) =>
        `The ${count} scheduled will not appear.`,
      hidden: 'It is not on the site any more.',
      unpublishHidden:
        'They are not on the site any more. What is written stays, so they can be published again.',
      unpublishPlanned: (count: number) =>
        `The schedule of ${count} is cancelled.`,
    },
    empty: 'No posts yet',
    endedNote:
      'Move the last day, or turn off "Set a last day" and save, to show it again.',
    endedTitle: (day: string) =>
      `Its time is over, so the site does not show it · Until ${day}`,
    endTooEarly: {
      atOnce: 'Choose today or a later day.',
      planned: 'Choose the first day or a later one.',
    },
    lastDay: 'Last day',
    method: 'When to publish',
    makeBoard: 'New board',
    noBoards: 'No boards yet',
    noCategory: 'No category',
    notPinned: 'Not pinned',
    number: 'Number',
    pastTime: 'Choose a time that is later than now.',
    period: 'Time on the site',
    pinned: 'Pinned',
    pinning: 'Pin',
    pinToTop: 'Keep at the top of the list',
    planned: 'Schedule',
    plannedFor: (time: string) => `${time}, scheduled`,
    plannedNote: (time: string) => `It will not appear at ${time}.`,
    plannedToast: 'Scheduled.',
    publication: 'Publication',
    publishAtOnce: { save: 'Publish', saved: 'Published.' },
    publishing: {
      both: (published: number, planned: number) =>
        `Published ${published} and scheduled ${planned}.`,
      over: (count: number) =>
        `The last day of ${count} is over. Open the post to change the day.`,
      late: (count: number) =>
        `The planned time of ${count} is over. Open the post to change the time.`,
      planned: (count: number) => `Scheduled ${count}.`,
    },
    publishedAt: 'Published',
    savedAt: 'Last saved',
    saveDraft: 'Save draft',
    search: 'Search by title',
    setEnd: 'Set a last day',
    settings: 'Board settings',
    stays: 'Stays',
    statuses: {
      draft: 'Draft',
      ended: 'Ended',
      published: 'Published',
      scheduled: 'Scheduled',
      unpublished: 'Unpublished',
    },
    thing: 'post',
    time: 'Time',
    untilMidnight: 'The site shows it until midnight of that day.',
    unpublishNote:
      'The site stops showing them at once. What is written stays, so they can be published again.',
    unpublishTitle: (count: number) =>
      count === 1 ? 'Unpublish the post?' : `Unpublish ${count} posts?`,
    zone: (name: string) => `In the time zone of the site (${name}).`,
  },
  ko: {
    add: '글쓰기',
    allCategories: '분류 전체',
    allStatuses: '상태 전체',
    atOnce: '바로 게시',
    author: '작성자',
    boards: '게시판',
    cancelPlan: {
      cancel: '닫기',
      unpublish: '예약 취소',
      unpublished: '예약을 취소했습니다.',
      unpublishNote2: '쓴 내용은 초안으로 남습니다.',
      unpublishTitle: '예약을 취소할까요?',
    },
    category: '분류',
    day: '게시할 날',
    editor: {
      unpublishNote: '사이트에서 바로 보이지 않습니다.',
      unpublishNote2: '쓴 내용은 남아 다시 게시할 수 있습니다.',
    },
    effects: {
      deletePlanned: (count: number) =>
        `예약된 ${count}건은 올라가지 않습니다.`,
      hidden: '이미 사이트에 보이지 않습니다.',
      unpublishHidden:
        '이미 사이트에 보이지 않습니다. 쓴 내용은 남아 다시 게시할 수 있습니다.',
      unpublishPlanned: (count: number) =>
        `예약된 ${count}건은 예약이 취소됩니다.`,
    },
    empty: '아직 쓴 글이 없습니다',
    endedNote:
      '끝나는 날을 늘리거나 [끝나는 날 정하기]를 끄고 저장하면 다시 보입니다.',
    endedTitle: (day: string) =>
      `게시 기간이 끝나 사이트에 보이지 않습니다 · ${day}까지`,
    endTooEarly: {
      atOnce: '오늘이나 그 뒤의 날을 고르세요.',
      planned: '시작하는 날이나 그 뒤의 날을 고르세요.',
    },
    lastDay: '끝나는 날',
    method: '게시 방법',
    makeBoard: '게시판 만들기',
    noBoards: '아직 만든 게시판이 없습니다',
    noCategory: '분류 없음',
    notPinned: '고정 안 함',
    number: '번호',
    pastTime: '지금보다 뒤의 시각을 고르세요.',
    period: '게시 기간',
    pinned: '고정',
    pinning: '상단 고정',
    pinToTop: '목록 맨 위에 고정',
    planned: '예약 게시',
    plannedFor: (time: string) => `${time} 예약`,
    plannedNote: (time: string) => `${time}에 올라가지 않습니다.`,
    plannedToast: '게시를 예약했습니다.',
    publication: '게시',
    publishAtOnce: { save: '게시', saved: '게시했습니다.' },
    publishing: {
      both: (published: number, planned: number) =>
        `${published}건을 게시하고 ${planned}건을 예약했습니다.`,
      over: (count: number) =>
        `${count}건은 끝나는 날이 지났습니다. 글을 열어 날을 고치세요.`,
      late: (count: number) =>
        `${count}건은 예약 시각이 지났습니다. 글을 열어 시각을 고치세요.`,
      planned: (count: number) => `${count}건의 게시를 예약했습니다.`,
    },
    publishedAt: '게시일',
    savedAt: '마지막 저장',
    saveDraft: '초안 저장',
    search: '제목으로 검색',
    setEnd: '끝나는 날 정하기',
    settings: '게시판 설정',
    stays: '계속 보임',
    statuses: {
      draft: '초안',
      ended: '기간 끝남',
      published: '게시',
      scheduled: '예약',
      unpublished: '내림',
    },
    thing: '글',
    time: '게시할 시각',
    untilMidnight: '그날 밤 12시까지 사이트에 보입니다.',
    unpublishNote:
      '사이트에서 바로 보이지 않습니다. 쓴 내용은 남아 다시 게시할 수 있습니다.',
    unpublishTitle: (count: number) =>
      count === 1 ? '게시를 내릴까요?' : `글 ${count}건의 게시를 내릴까요?`,
    zone: (name: string) => `사이트 시간대(${name})의 시각입니다.`,
  },
}

/** Of the badges. */
export const STATUS_TONES = {
  draft: 'neutral',
  ended: 'neutral',
  published: 'success',
  scheduled: 'primary',
  unpublished: 'neutral',
} as const

/** Posts are counted in another way than pages, and have no old slugs. */
const SHARED: Record<Locale, Partial<ContentText>> = {
  en: { deleteAll: ' Translations are deleted too.' },
  ko: {
    deleteAll: ' 번역도 함께 지워집니다.',
    deleteLive: (count) =>
      ` 게시 중인 ${count}건은 사이트에서도 바로 사라집니다.`,
    deleteMany: (count) => `글 ${count}건을 삭제할까요?`,
    more: (count) => `외 ${count}건`,
    unpublishDrafts: (count) => ` 함께 고른 초안 ${count}건은 그대로 둡니다.`,
  },
}

export const postsText = (locale: Locale) => ({
  ...TEXT[locale],
  /** Words that posts share with pages. */
  shared: {
    ...contentText(locale, locale === 'ko' ? '글' : 'the posts'),
    ...SHARED[locale],
  } as ContentText,
})

export type PostsText = ReturnType<typeof postsText>
