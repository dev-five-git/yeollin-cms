import {
  DAY,
  DEMO_NOW,
  type DemoServer,
  json,
  pageOf,
  type TrashBlock,
} from '@/lib/demo'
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
import {
  type Attachment,
  ATTACHMENTS_API,
  isPublished,
  NO_CATEGORY,
  POSTS_API,
  type PostStatus,
} from './posts-api'
import { localTime } from './site-time'

const ME = 'admin'

/** What the server keeps about a post besides its content. */
interface Own {
  attachments: Attachment[]
  boardId: string
  categoryId: string | null
  number: number
  /** Last day, such as 2026-11-09. */
  endsOn: string | null
  optionsEdit: DemoEntry['contentEdit']
  pinned: boolean
  /** When to publish it, instead of at once. */
  publishAt: string | null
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
    'scheduled',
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
  ['홈페이지 개편 안내', '', 0, 'unpublished', 'missing'],
  [
    '여름 특별전 종료 안내',
    'Summer exhibition is over',
    0,
    'ended',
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
const FILES: Attachment[] = [
  {
    id: 'attachment-poster',
    mimeType: 'application/pdf',
    name: '축제 안내 포스터.pdf',
    sizeBytes: 1_887_437,
  },
  {
    id: 'attachment-plan',
    mimeType:
      'application/vnd.openxmlformats-officedocument.spreadsheetml.sheet',
    name: '체험 프로그램 일정.xlsx',
    sizeBytes: 32_768,
  },
]
const START = new Date(DEMO_NOW).getTime()

const at = (days: number) => new Date(START - days * DAY).toISOString()
/** Nine o'clock in Seoul, in a few days. */
export const plannedAt = () =>
  `${new Date(Date.now() + 5 * DAY).toISOString().slice(0, 10)}T00:00:00.000Z`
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
    // A planned one is still to come, whenever someone opens the demo.
    const published =
      status === 'draft'
        ? null
        : status === 'scheduled'
          ? plannedAt()
          : at(index * 3)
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
      attachments: index === 0 && known ? FILES : [],
      author,
      boardId: board.id,
      categoryId: take(
        category === undefined ? undefined : board.categories[category]?.id,
      ),
      firstPublishedAt: published,
      firstPublishedBy: published && author,
      number: first + count - index,
      optionsEdit: { editedAt: null, editedBy: null, revision: 0 },
      endsOn: status === 'ended' ? '2026-08-31' : null,
      pinned,
      publishAt: status === 'scheduled' ? published : null,
      publishedAt: isPublished(status) ? published : null,
      status: isPublished(status) ? 'published' : 'draft',
      ...(outdated && { textChangedAt: published, textRevision: 2 }),
      translations,
      updatedAt: published ?? made,
      updatedBy: author,
    }
  })
}

function statusOf(post: DemoPost, today: string): PostStatus {
  const { endsOn, firstPublishedAt, publishedAt, status } = post
  if (status === 'draft') return firstPublishedAt ? 'unpublished' : 'draft'
  if (publishedAt && publishedAt > new Date().toISOString()) return 'scheduled'
  return endsOn && endsOn < today ? 'ended' : 'published'
}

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
  const timeZone = () =>
    ((server.settings.site ?? {}) as { timeZone?: string }).timeZone ??
    'Asia/Seoul'
  const today = () =>
    localTime(new Date().toISOString(), timeZone()).split(' ')[0]
  const shown = (post: DemoPost) => ({
    ...answerOf(post, languages()),
    status: statusOf(post, today()),
  })

  /** A board with how many posts it has now. */
  const counted = (board: Board): Board => {
    const own = posts.filter(({ boardId }) => boardId === board.id)
    const live = own.filter(
      (post) => statusOf(post, today()) === 'published',
    ).length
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
          (!get('status') || statusOf(post, today()) === get('status')),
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

  /** Why a post cannot come back, whose board is gone. */
  const withoutBoard = (boardId: string): TrashBlock => {
    const board = server.deleted.find(({ id }) => id === boardId)
    if (!board) {
      return {
        first: null,
        note: {
          en: 'The board of this post has been deleted for good.',
          ko: '이 글이 있던 게시판이 영구 삭제되었습니다.',
        },
        title: {
          en: 'This post cannot be restored',
          ko: '이 글은 복원할 수 없습니다',
        },
      }
    }
    return {
      first: {
        id: board.id,
        label: { en: 'Restore the board', ko: '게시판 복원' },
      },
      note: {
        en: `The board ${board.name} of this post is in the trash as well. Its posts come back with it, and it comes back private.`,
        ko: `이 글이 있던 '${board.name}' 게시판도 휴지통에 있습니다. 게시판을 복원하면 글도 함께 돌아옵니다. 게시판은 비공개로 돌아옵니다.`,
      },
      title: { en: 'Restore the board first', ko: '게시판을 먼저 복원하세요' },
    }
  }

  /** Boards of the posts that were deleted by themselves, by their ID. */
  const alone = new Map<string, string>()
  /** How many posts went into the trash with a board. */
  const inside = new Map<string, number>()
  const discard = (post: DemoPost) => {
    if (!server.keepsDeleted()) return
    alone.set(post.id, post.boardId)
    server.deleted.unshift({
      deletedAt: new Date().toISOString(),
      deletedBy: ME,
      id: post.id,
      kind: 'content.posts',
      name: post.title,
      restore: () => {
        if (!boards().some(({ id }) => id === post.boardId)) {
          return withoutBoard(post.boardId)
        }
        posts.push({ ...post, publishedAt: null, status: 'draft' })
        return undefined
      },
    })
  }

  /** The moment when clocks at the site show a time. */
  const moment = (value: string) => {
    if (!value) return null
    const wanted = Date.parse(value.length > 16 ? value : `${value}Z`)
    if (value.length > 16) return new Date(wanted).toISOString()
    const seen = localTime(new Date(wanted).toISOString(), timeZone())
    const ahead = Date.parse(`${seen.replace(' ', 'T')}Z`) - wanted
    return new Date(wanted - ahead).toISOString()
  }

  const uploads = new Map<string, { content: Blob; file: Attachment }>()
  const upload = (content: File) => {
    const file = {
      id: `attachment-${server.next()}`,
      mimeType: content.type,
      name: content.name,
      sizeBytes: content.size,
    }
    uploads.set(file.id, { content, file })
    return json(file)
  }
  const filesOf = (post: DemoPost, ids: string[]) =>
    ids.flatMap(
      (id) =>
        post.attachments.find((file) => file.id === id) ??
        uploads.get(id)?.file ??
        [],
    )

  /** What people choose besides the content. */
  const optionsOf = (post: DemoPost, body: Record<string, unknown>) => ({
    attachments: Array.isArray(body.attachments)
      ? filesOf(post, body.attachments.map(String))
      : post.attachments,
    categoryId:
      body.categoryId === undefined
        ? post.categoryId
        : String(body.categoryId) || null,
    endsOn:
      body.endsOn === undefined ? post.endsOn : String(body.endsOn) || null,
    pinned: body.pinned === undefined ? post.pinned : body.pinned === true,
    publishAt:
      body.publishAt === undefined
        ? post.publishAt
        : moment(String(body.publishAt)),
  })
  type Options = ReturnType<typeof optionsOf>

  /** Why the server would refuse them, if it does. */
  const refusalOf = ({ endsOn, publishAt }: Options) => {
    const now = new Date().toISOString()
    if (publishAt && publishAt <= now) return 'PAST_TIME'
    const start = publishAt
      ? localTime(publishAt, timeZone()).split(' ')[0]
      : today()
    return endsOn && endsOn < start ? 'END_TOO_EARLY' : undefined
  }
  const refuse = (code: string) => json({ code, error: code }, 400)

  const choose = (post: DemoPost, options: Options) => {
    const waits = statusOf(post, today()) === 'scheduled'
    const moved = options.publishAt !== post.publishAt
    const names = Object.keys(options) as (keyof Options)[]
    if (names.every((name) => options[name] === post[name])) return
    Object.assign(post, options)
    post.optionsEdit = {
      editedAt: new Date().toISOString(),
      editedBy: ME,
      revision: post.optionsEdit.revision + 1,
    }
    if (waits && moved) {
      post.publishedAt = options.publishAt ?? new Date().toISOString()
      post.firstPublishedAt = post.publishedAt
    }
  }

  return {
    answer: ({ body, file, method, path, url }: DemoRequest) => {
      if (path === ATTACHMENTS_API && file) return upload(file)
      if (path.startsWith(`${ATTACHMENTS_API}/`)) {
        const id = path.slice(ATTACHMENTS_API.length + 1)
        return new Response(uploads.get(id)?.content ?? new Blob([id]))
      }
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
      const options = known && optionsOf(known, body)
      if (known && options) {
        const status = statusOf(known, today())
        const changed =
          options.publishAt !== known.publishAt ||
          options.endsOn !== known.endsOn
        const publishes = path.endsWith('/publish')
        const code = (publishes || changed) && refusalOf(options)
        const over = status === 'published' || status === 'ended'
        if (code && !(over && code === 'PAST_TIME')) return refuse(code)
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
          attachments: [],
          boardId: String(body.boardId),
          categoryId: null,
          endsOn: null,
          number: numbers,
          optionsEdit: { editedAt: null, editedBy: null, revision: 0 },
          pinned: false,
          publishAt: null,
          slug: '',
        } satisfies Partial<DemoPost>)
        choose(post, optionsOf(post, body))
      }
      if (options && method === 'PUT') choose(post, options)
      if (path.endsWith('/publish') && post.publishAt) {
        Object.assign(post, {
          firstPublishedAt: post.publishAt,
          publishedAt: post.publishAt,
        })
      }
      if (path.endsWith('/unpublish')) {
        const planned =
          post.publishAt && post.firstPublishedAt === post.publishAt
        Object.assign(post, {
          firstPublishedAt: planned ? null : post.firstPublishedAt,
          publishAt: null,
        })
      }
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
      inside.set(board, own.length)
      return () => void posts.push(...own)
    },
    /** What is gone with boards that are deleted for good. */
    losses: (items: string[], all: string[]) => {
      const count = items.reduce((sum, id) => sum + (inside.get(id) ?? 0), 0)
      const left = server.deleted.filter(
        ({ id }) => !all.includes(id) && items.includes(alone.get(id) ?? ''),
      ).length
      const called = (posts: number) => (posts === 1 ? 'post' : 'posts')
      const notes = [
        ...(count
          ? [
              {
                en: `${count} ${called(count)} and the attachments are deleted for good as well.`,
                ko: `글 ${count}건과 첨부 파일도 함께 영구 삭제됩니다.`,
              },
            ]
          : []),
        ...(left
          ? [
              {
                en: `${left} ${called(left)} of this board, in the trash apart from it, cannot come back either.`,
                ko: `휴지통에 따로 있는 이 게시판의 글 ${left}건도 복원할 수 없게 됩니다.`,
              },
            ]
          : []),
      ]
      return notes.length > 0
        ? {
            en: notes.map(({ en }) => en).join(' '),
            ko: notes.map(({ ko }) => ko).join(' '),
          }
        : null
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
