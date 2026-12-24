import {
  DAY,
  DEMO_NOW,
  DEMO_USER,
  type DemoServer,
  json,
  pageOf,
} from '@/lib/demo'
import type { DemoRequest } from '@/lib/plugin-parts'

import type { Board } from './api'
import { NO_CATEGORY, type Post, type PostStatus } from './posts-api'

type Language = Post['languages'][number]['state']

/** What the newest posts are: title, category, status, English, and pinned. */
const NEWEST: [string, number, PostStatus, Language, boolean?][] = [
  ['2026 시민 문화 축제 참가 안내', 1, 'published', 'complete', true],
  ['연말 휴관 안내', 0, 'published', 'draft', true],
  ['11월 교육 프로그램 모집', 1, 'draft', 'missing'],
  ['2026 하반기 채용 공고', 2, 'published', 'complete'],
  ['홈페이지 개편 안내', 0, 'draft', 'missing'],
  ['여름 특별전 종료 안내', 0, 'unpublished', 'outdated'],
]
const OLDER = [
  '전시실 정기 점검 안내',
  '주차장 이용 안내',
  '시민 강좌 수강생 모집',
  '자원봉사자 모집',
  '대관 신청 일정',
  '도서관 운영 시간 변경',
  '어린이 체험 교실',
  '공연 관람 예절',
]
const AUTHORS = [DEMO_USER, 'editor', 'seojun']
const START = new Date(DEMO_NOW).getTime()

const at = (days: number) => new Date(START - days * DAY).toISOString()

/** The posts of a board, as many as it says, the newest first. */
function write(board: Board, first: number): Post[] {
  const count = board.posts ?? 0
  const spare = board.categories.flatMap(({ id, posts = 0 }) =>
    Array.from({ length: posts }, () => id),
  )
  const take = (wanted?: string) => {
    const place = wanted === undefined ? 0 : spare.indexOf(wanted)
    return spare.splice(Math.max(place, 0), 1)[0] ?? null
  }
  return Array.from({ length: count }, (_, index) => {
    const known = board.slug === 'notice' ? NEWEST[index] : undefined
    const [title, category, status, english, pinned = false] = known ?? [
      `${OLDER[index % OLDER.length]} ${Math.floor(index / OLDER.length) + 1}`,
      undefined,
      board.public ? 'published' : 'draft',
      (['complete', 'complete', 'draft', 'missing'] as const)[index % 4],
    ]
    const written = at(index * 3 + 1)
    const published = status === 'draft' ? null : at(index * 3)
    return {
      author: AUTHORS[index % AUTHORS.length],
      boardId: board.id,
      categoryId: take(
        category === undefined ? undefined : board.categories[category]?.id,
      ),
      createdAt: written,
      firstPublishedAt: published,
      id: `post-${board.slug}-${count - index}`,
      languages: [
        { locale: 'ko', state: 'complete' },
        { locale: 'en', state: english },
      ],
      number: first + count - index,
      pinned,
      publishedAt: status === 'published' ? published : null,
      status,
      title,
    }
  })
}

const timeOf = ({ createdAt, firstPublishedAt, publishedAt }: Post) =>
  publishedAt ?? firstPublishedAt ?? createdAt

export function demoPosts(server: DemoServer, boards: () => Board[]) {
  let posts: Post[] = []
  for (const board of boards()) posts.push(...write(board, posts.length))

  /** A board with how many posts it has now. */
  const counted = (board: Board): Board => {
    const own = posts.filter(({ boardId }) => boardId === board.id)
    const live = own.filter(({ status }) => status === 'published').length
    return {
      ...board,
      categories: board.categories.map((category) => ({
        ...category,
        posts: own.filter(({ categoryId }) => categoryId === category.id)
          .length,
      })),
      posts: own.length,
      publishedPosts: board.public ? live : 0,
    }
  }

  const list = (url: URL) => {
    const get = (name: string) => url.searchParams.get(name) ?? ''
    const board = boards().find(({ id }) => id === get('board'))
    if (!board) return json({ code: 'NOT_FOUND', error: 'No board' }, 404)
    const search = get('search').trim().toLowerCase()
    const found = posts.filter(
      (post) =>
        post.boardId === board.id &&
        post.title.toLowerCase().includes(search) &&
        (!get('category') ||
          (post.categoryId ?? NO_CATEGORY) === get('category')) &&
        (!get('status') || post.status === get('status')) &&
        (!get('incomplete') ||
          post.languages.some(
            ({ locale, state }) =>
              locale === get('incomplete') && state !== 'complete',
          )),
    )
    const turn = get('order') === 'asc' ? 1 : -1
    const byTitle = get('sort') === 'title'
    const narrowed = ['search', 'category', 'status', 'incomplete'].some(get)
    const pinnedFirst =
      board.pinningEnabled && !byTitle && turn < 0 && !narrowed
    found.sort(
      (a, b) =>
        (pinnedFirst ? Number(b.pinned) - Number(a.pinned) : 0) ||
        turn *
          (byTitle
            ? a.title.localeCompare(b.title, 'ko')
            : timeOf(a).localeCompare(timeOf(b))),
    )
    const { items, page, pageSize } = pageOf(found, url, 20)
    return json({ entries: items, page, pageSize, total: found.length })
  }

  const discard = (post: Post) => {
    posts = posts.filter((other) => other !== post)
    if (!server.keepsDeleted()) return
    server.deleted.unshift({
      deletedAt: new Date().toISOString(),
      deletedBy: DEMO_USER,
      id: post.id,
      kind: 'content.posts',
      name: post.title,
      restore: () => {
        const status = post.firstPublishedAt ? 'unpublished' : 'draft'
        posts = [...posts, { ...post, publishedAt: null, status }]
        return undefined
      },
    })
  }

  return {
    answer: ({ method, path, url }: DemoRequest) => {
      const [, id, action] =
        path.match(/^\/api\/boards\/posts(?:\/([^/]+))?(?:\/(\w+))?$/) ?? []
      if (!id) return list(url)
      const post = posts.find((other) => other.id === id)
      if (!post) return json({ code: 'NOT_FOUND', error: 'No post' }, 404)
      if (method === 'DELETE') {
        discard(post)
        return json({ deletedId: id })
      }
      const now = new Date().toISOString()
      const after: Post =
        action === 'publish'
          ? {
              ...post,
              firstPublishedAt: post.firstPublishedAt ?? now,
              publishedAt: now,
              status: 'published',
            }
          : action === 'unpublish'
            ? { ...post, publishedAt: null, status: 'unpublished' }
            : post
      posts = posts.map((other) => (other === post ? after : other))
      return json(after)
    },
    counted,
    /** Posts that had one of the categories have none from now on. */
    forget: (categories: string[]) => {
      posts = posts.map((post) =>
        post.categoryId && categories.includes(post.categoryId)
          ? { ...post, categoryId: null }
          : post,
      )
    },
  }
}
