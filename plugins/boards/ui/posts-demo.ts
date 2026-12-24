import { DAY, DEMO_NOW, type DemoServer, json, pageOf } from '@/lib/demo'
import {
  answerContent,
  answerOf,
  changeDefault,
  type DemoEntry,
  newEntry,
  wordsOf,
} from '@/lib/demo-content'
import type { DemoDocument, DemoRequest } from '@/lib/plugin-parts'

import type { Board } from './api'
import { NO_CATEGORY, POSTS_API, type PostStatus } from './posts-api'

const ME = 'admin'

/** What the server keeps about a post besides its content. */
interface Own {
  boardId: string
  categoryId: string | null
  number: number
  optionsEdit: DemoEntry['contentEdit']
  pinned: boolean
}

type DemoPost = DemoEntry & Own

/** What the newest posts are: titles, category, status, English, and pinned. */
const NEWEST: [string, string, number, PostStatus, string, boolean?][] = [
  [
    '2026 시민 문화 축제 참가 안내',
    'Citizens festival 2026',
    1,
    'published',
    'complete',
    true,
  ],
  [
    '연말 휴관 안내',
    'Closed at the end of the year',
    0,
    'published',
    'draft',
    true,
  ],
  ['11월 교육 프로그램 모집', '', 1, 'draft', 'missing'],
  [
    '2026 하반기 채용 공고',
    'Jobs, second half of 2026',
    2,
    'published',
    'complete',
  ],
  ['홈페이지 개편 안내', '', 0, 'draft', 'missing'],
  [
    '여름 특별전 종료 안내',
    'Summer exhibition is over',
    0,
    'unpublished',
    'outdated',
  ],
]
const OLDER = [
  ['전시실 정기 점검 안내', 'Gallery maintenance'],
  ['주차장 이용 안내', 'Parking'],
  ['시민 강좌 수강생 모집', 'Courses for citizens'],
  ['자원봉사자 모집', 'Volunteers wanted'],
  ['대관 신청 일정', 'Renting our halls'],
  ['도서관 운영 시간 변경', 'New hours of the library'],
  ['어린이 체험 교실', 'Workshops for children'],
  ['공연 관람 예절', 'Etiquette at concerts'],
]
const AUTHORS = [ME, 'editor', 'seojun']
const FESTIVAL =
  '<p>11월 8일(토)과 9일(일) 이틀 동안 한빛문화재단 앞마당에서 시민 문화 축제가 열립니다. 공연·체험·전시를 누구나 무료로 즐길 수 있습니다.</p><h3>참가 신청</h3><p>체험 프로그램은 미리 신청해야 합니다. 신청은 11월 5일까지 받습니다.</p>'
const START = new Date(DEMO_NOW).getTime()

const at = (days: number) => new Date(START - days * DAY).toISOString()
const written = (html: string) => ({
  body: { html },
  heroAlt: '',
  heroImage: null,
})

/** The posts of a board, as many as it says, the newest first. */
function write(board: Board, first: number): DemoPost[] {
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
    const [older, olderInEnglish] = OLDER[index % OLDER.length]
    const round = Math.floor(index / OLDER.length) + 1
    const [title, inEnglish, category, status, english, pinned = false] =
      known ?? [
        `${older} ${round}`,
        `${olderInEnglish} ${round}`,
        undefined,
        board.public ? 'published' : 'draft',
        'complete',
      ]
    const made = at(index * 3 + 1)
    const published = status === 'draft' ? null : at(index * 3)
    const author = AUTHORS[index % AUTHORS.length]
    const outdated = english === 'outdated'
    const complete = english === 'complete' || outdated
    const translations: DemoEntry['translations'] = {}
    if (english !== 'missing') {
      translations.en = {
        complete,
        fields: written(complete ? `<p>${inEnglish}</p>` : ''),
        revision: 1,
        sourceRevision: 1,
        title: inEnglish,
        updatedAt: made,
        updatedBy: author,
      }
    }
    return {
      ...newEntry(
        'posts',
        `post-${board.slug}-${count - index}`,
        title,
        '',
        written(index === 0 && known ? FESTIVAL : `<p>${title}입니다.</p>`),
        made,
      ),
      author,
      boardId: board.id,
      categoryId: take(
        category === undefined ? undefined : board.categories[category]?.id,
      ),
      firstPublishedAt: published,
      firstPublishedBy: published && author,
      number: first + count - index,
      optionsEdit: { editedAt: null, editedBy: null, revision: 0 },
      pinned,
      publishedAt: status === 'published' ? published : null,
      status: status === 'published' ? 'published' : 'draft',
      ...(outdated && { textChangedAt: published, textRevision: 2 }),
      translations,
      updatedAt: published ?? made,
      updatedBy: author,
    }
  })
}

const statusOf = ({ firstPublishedAt, status }: DemoEntry): PostStatus =>
  status === 'draft' && firstPublishedAt ? 'unpublished' : status

const timeOf = ({
  createdAt,
  firstPublishedAt,
  publishedAt,
}: Pick<DemoEntry, 'createdAt' | 'firstPublishedAt' | 'publishedAt'>) =>
  publishedAt ?? firstPublishedAt ?? createdAt

export function demoPosts(server: DemoServer, boards: () => Board[]) {
  const posts: DemoPost[] = []
  for (const board of boards()) posts.push(...write(board, posts.length))
  let numbers = posts.length

  const languages = () => {
    const { defaultLocale, languages: others = [] } = (server.settings.site ??
      {}) as { defaultLocale?: string; languages?: { code: string }[] }
    return [
      ...new Set([defaultLocale ?? 'ko', ...others.map(({ code }) => code)]),
    ]
  }
  const shown = (post: DemoPost) => ({
    ...answerOf(post, languages()),
    status: statusOf(post),
  })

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
    const found = posts
      .filter(
        (post) =>
          post.boardId === board.id &&
          post.title.toLowerCase().includes(search) &&
          (!get('category') ||
            (post.categoryId ?? NO_CATEGORY) === get('category')) &&
          (!get('status') || statusOf(post) === get('status')),
      )
      .map(shown)
      .filter(
        (post) =>
          !get('incomplete') ||
          post.languages.some(
            ({ locale, state }) =>
              locale === get('incomplete') && state !== 'complete',
          ),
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

  const discard = (post: DemoPost) => {
    if (!server.keepsDeleted()) return
    server.deleted.unshift({
      deletedAt: new Date().toISOString(),
      deletedBy: ME,
      id: post.id,
      kind: 'content.posts',
      name: post.title,
      restore: () => {
        posts.push({ ...post, publishedAt: null, status: 'draft' })
        return undefined
      },
    })
  }

  /** The category and the pin, which the content knows nothing of. */
  const choose = (post: DemoPost, body: Record<string, unknown>) => {
    const categoryId =
      body.categoryId === undefined
        ? post.categoryId
        : String(body.categoryId) || null
    const pinned =
      body.pinned === undefined ? post.pinned : body.pinned === true
    if (categoryId === post.categoryId && pinned === post.pinned) return
    Object.assign(post, { categoryId, pinned })
    post.optionsEdit = {
      editedAt: new Date().toISOString(),
      editedBy: ME,
      revision: post.optionsEdit.revision + 1,
    }
  }

  return {
    answer: ({ body, method, path, url }: DemoRequest) => {
      if (path === POSTS_API && method === 'GET') return list(url)
      const id = path.slice(POSTS_API.length + 1).split('/')[0]
      const known = posts.find((post) => post.id === id)
      const gone = server.deleted.find((item) => item.id === id)
      if (id && !known) {
        return gone
          ? json(
              {
                code: 'DELETED',
                deletedAt: gone.deletedAt,
                deletedBy: gone.deletedBy,
                restorable: server.keepsDeleted(),
              },
              410,
            )
          : json({ code: 'NOT_FOUND', error: 'No post' }, 404)
      }
      const before = posts.length
      const answer = answerContent(
        posts,
        POSTS_API,
        path,
        method,
        // Posts have no slug. This one belongs to no other.
        method === 'POST' && !id ? { ...body, slug: `new-${numbers}` } : body,
        url,
        () => `post-${server.next()}`,
        languages(),
      )
      if (!answer) return null
      if (known && method === 'DELETE') {
        discard(known)
        return json({ deletedId: id })
      }
      if (path.includes('/translations/')) {
        return json(answer.body, answer.status)
      }
      const post = known ?? posts[0]
      if (posts.length > before) {
        numbers += 1
        Object.assign(post, {
          boardId: String(body.boardId),
          categoryId: null,
          number: numbers,
          optionsEdit: { editedAt: null, editedBy: null, revision: 0 },
          pinned: false,
          slug: '',
        } satisfies Partial<DemoPost>)
      }
      if (method === 'PUT' || posts.length > before) choose(post, body)
      return json(shown(post), answer.status)
    },
    changeDefaultLanguage: (from: string, to: string) =>
      posts.forEach((post) => changeDefault(post, from, to)),
    counted,
    documents: (): DemoDocument[] =>
      posts.map((post) => ({
        collection: 'posts',
        id: post.id,
        label: { en: 'Posts', ko: '게시판 글' },
        languages: answerOf(post, [
          ...new Set([...languages(), ...Object.keys(post.translations)]),
        ]).languages,
        source: JSON.stringify([post.fields, post.translations]),
        status: post.status,
        texts: languages().flatMap((locale, index) => {
          const { fields, title } = index
            ? (post.translations[locale] ?? {})
            : post
          return fields
            ? [{ locale, text: wordsOf(fields), title: title ?? '' }]
            : []
        }),
        title: post.title,
        updatedAt: post.updatedAt,
      })),
    /** Takes the posts of a board away. Answers with what brings them back. */
    discardAll: (board: string) => {
      const own = posts.filter(({ boardId }) => boardId === board)
      const others = posts.filter(({ boardId }) => boardId !== board)
      posts.splice(0, posts.length, ...others)
      return () => void posts.push(...own)
    },
    /** Posts that had one of the categories have none from now on. */
    forget: (categories: string[]) => {
      for (const post of posts) {
        if (post.categoryId && categories.includes(post.categoryId)) {
          post.categoryId = null
        }
      }
    },
  }
}
