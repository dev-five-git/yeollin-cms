import type { ContentReview } from '@/lib/content'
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

type DemoPost = DemoEntry &
  Own & {
    /** With the changes that visitors do not see yet. */
    apart?: DemoPost
    /** Who approved it last, until someone asks again. */
    approval?: { at: string; by: string }
    review?: ContentReview
  }

/** What stays with a post when it becomes what its changes say. */
const KEPT = [
  'approval',
  'author',
  'boardId',
  'createdAt',
  'firstPublishedAt',
  'firstPublishedBy',
  'id',
  'number',
  'publishedAt',
  'review',
  'status',
] as const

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
  const { endsOn, firstPublishedAt, publishedAt, review, status } = post
  if (status === 'draft') {
    if (review) return review.state === 'requested' ? 'inReview' : 'rejected'
    return firstPublishedAt ? 'unpublished' : 'draft'
  }
  if (publishedAt && publishedAt > new Date().toISOString()) return 'scheduled'
  return endsOn && endsOn < today ? 'ended' : 'published'
}

const timeOf = ({
  createdAt,
  firstPublishedAt,
  publishedAt,
}: Pick<DemoEntry, 'createdAt' | 'firstPublishedAt' | 'publishedAt'>) =>
  publishedAt ?? firstPublishedAt ?? createdAt

const requestedBy = (
  requestedBy: string,
  hours: number,
  rejected?: string,
): ContentReview => ({
  decidedAt: rejected ? at(hours / 24 - 0.1) : null,
  decidedBy: rejected ? 'editor' : null,
  reason: rejected ?? null,
  requestedAt: at(hours / 24),
  requestedBy,
  state: rejected ? 'rejected' : 'requested',
})

/** Some posts wait for the people who try the demo to approve them. */
function request(posts: DemoPost[]) {
  const find = (title: string) => posts.find((post) => post.title === title)
  const change = (post: DemoPost, body: string, more: Partial<DemoPost>) => {
    const by = more.updatedBy ?? 'seojun'
    post.apart = {
      ...structuredClone(post),
      fields: written(body),
      status: 'draft',
      updatedAt: at(0.2),
      updatedBy: by,
      ...more,
    }
  }
  const course = find('11월 교육 프로그램 모집')
  if (course) {
    Object.assign(course, {
      attachments: [
        {
          id: 'attachment-course',
          mimeType: 'application/pdf',
          name: '교육 일정표.pdf',
          sizeBytes: 245_760,
        },
      ],
      author: 'seojun',
      fields: written(
        '<p>11월 한 달 동안 시민 문화 교육 프로그램 수강생을 모집합니다.</p><ul><li><p>대상: 성인 누구나 (회차별 20명)</p></li><li><p>신청: 11월 3일까지 홈페이지에서</p></li></ul>',
      ),
      review: requestedBy('seojun', 5),
      updatedBy: 'seojun',
    })
  }
  const jobs = find('2026 하반기 채용 공고')
  if (jobs) {
    const text = (day: string) =>
      `<p>2026년 하반기 직원 채용의 원서 접수를 받습니다.</p><ul><li><p>접수 마감: ${day} 18시까지</p></li><li><p>접수 방법: 채용 누리집에서 온라인 접수</p></li></ul>`
    const file = (id: string, name: string, sizeBytes: number) => ({
      id: `attachment-${id}`,
      mimeType: 'application/pdf',
      name,
      sizeBytes,
    })
    jobs.fields = written(text('10월 31일'))
    jobs.attachments = [file('jobs', '채용 공고문.pdf', 312_320)]
    change(jobs, text('11월 14일'), {
      attachments: [file('jobs-new', '채용 공고문(변경).pdf', 317_440)],
    })
    jobs.review = requestedBy('seojun', 3)
  }
  const gallery = find('전시실 정기 점검 안내 2')
  if (gallery) {
    change(gallery, '<p>전시실을 12월 31일까지 점검합니다.</p>', {})
    gallery.review = requestedBy(
      'seojun',
      30,
      '점검이 끝나는 날을 1월 2일로 고쳐 주세요.',
    )
  }
  const [press, own, wrong] = posts.filter(
    ({ boardId }) => boardId === 'board-press',
  )
  const draft = { firstPublishedAt: null, publishedAt: null, status: 'draft' }
  Object.assign(press, draft, {
    author: 'seojun',
    review: requestedBy('seojun', 20),
    title: '보도자료: 시민 문화 축제 개최',
    updatedBy: 'seojun',
  })
  Object.assign(own, draft, {
    author: ME,
    review: requestedBy(ME, 26),
    title: '보도자료: 새 누리집 공개',
    updatedBy: ME,
  })
  Object.assign(wrong, draft, {
    author: 'seojun',
    review: requestedBy(
      'seojun',
      50,
      '게시판 양식에 맞게 제목과 첨부 파일을 고쳐 주세요.',
    ),
    title: '보도자료: 겨울 특별전',
    updatedBy: 'seojun',
  })
}

export function demoPosts(server: DemoServer, boards: () => Board[]) {
  const posts: DemoPost[] = []
  for (const board of boards()) posts.push(...write(board, posts.length))
  request(posts)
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
  const editOf = ({ apart }: DemoPost) =>
    apart ? { editedAt: apart.updatedAt, editedBy: apart.updatedBy } : null
  /** As visitors see it. */
  const shown = (post: DemoPost) => {
    const { apart: _, ...answer } = answerOf(post, languages())
    return {
      ...answer,
      approval: post.approval ?? null,
      edit: editOf(post),
      review: post.review ?? null,
      status: statusOf(post, today()),
    }
  }
  /** With the changes that they do not see yet. */
  const whole = (post: DemoPost) => {
    const now = shown(post)
    if (!post.apart) return now
    const kept = Object.fromEntries(KEPT.map((name) => [name, now[name]]))
    return { ...shown(post.apart), ...kept, edit: now.edit }
  }
  const boardOf = (post: DemoPost) =>
    boards().find(({ id }) => id === post.boardId)

  /** Lets a post say what its changes do. */
  const takeOver = (post: DemoPost) => {
    const { apart } = post
    if (!apart) return
    const kept = Object.fromEntries(KEPT.map((name) => [name, post[name]]))
    Object.assign(post, apart, kept)
    delete post.apart
  }
  /** Puts the changes on the site, at the time that they have. */
  const finish = (post: DemoPost) => {
    const waits = statusOf(post, today()) === 'scheduled'
    const planned = post.publishAt
    takeOver(post)
    if (!waits) post.publishAt = planned
    else if (post.publishAt !== planned) {
      post.publishedAt = post.publishAt ?? new Date().toISOString()
      post.firstPublishedAt = post.publishedAt
    }
  }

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
      reviewPosts: own.filter(({ review }) => review).length,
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
          (!get('status') ||
            statusOf(post, today()) === get('status') ||
            (post.review &&
              get('status') ===
                { rejected: 'rejected', requested: 'inReview' }[
                  post.review.state
                ])),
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
    const waits = !post.apart && statusOf(post, today()) === 'scheduled'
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

  const versionOf = (post: DemoPost) => ({
    attachments: post.attachments,
    categoryId: post.categoryId,
    endsOn: post.endsOn,
    pinned: post.pinned,
    publishAt: post.publishAt,
    texts: languages().map((locale, index) => {
      const text = index ? post.translations[locale] : post
      return {
        complete: index ? post.translations[locale]?.complete === true : true,
        fields: text?.fields ?? written(''),
        locale,
        title: text?.title ?? '',
      }
    }),
  })
  const conflict = (code: string) => json({ code, error: code }, 409)

  /** Asking for an approval, taking it back, and what waits for it. */
  const answerReview = (post: DemoPost, method: string, step: string) => {
    if (step === 'changes') {
      if (!post.apart) return conflict('NO_CHANGES')
      if (method === 'GET') {
        return json({ after: versionOf(post.apart), before: versionOf(post) })
      }
      if (post.review?.state === 'requested') return conflict('IN_REVIEW')
      delete post.apart
      delete post.review
      return json(shown(post))
    }
    if (method === 'DELETE') {
      if (post.review?.state !== 'requested') return conflict('REVIEW_GONE')
      delete post.review
      return json(whole(post))
    }
    if (!boardOf(post)?.approvalEnabled) return conflict('APPROVAL_DISABLED')
    if (post.status === 'published' && !post.apart) {
      return conflict('NO_CHANGES')
    }
    const { fields, title } = post.apart ?? post
    const missing = [
      ...(title ? [] : ['title']),
      ...((fields.body as { html: string }).html ? [] : ['body']),
    ]
    if (missing.length > 0) {
      return json({ code: 'INCOMPLETE', error: 'INCOMPLETE', missing }, 400)
    }
    const over = ['published', 'ended'].includes(statusOf(post, today()))
    const code = !over && refusalOf(post.apart ?? post)
    if (code) return refuse(code)
    if (post.review?.state !== 'requested') {
      delete post.approval
      post.review = {
        decidedAt: null,
        decidedBy: null,
        reason: null,
        requestedAt: new Date().toISOString(),
        requestedBy: ME,
        state: 'requested',
      }
    }
    return json(whole(post))
  }

  /** The list of what waits for an approval, and deciding about it. */
  const answerReviews = ({ body, method, path, url }: DemoRequest) => {
    if (method === 'GET') {
      const state = url.searchParams.get('state') ?? 'requested'
      const time = ({ review }: DemoPost) =>
        (state === 'requested' ? review?.requestedAt : review?.decidedAt) ?? ''
      const all = posts
        .filter(({ review }) => review?.state === state)
        .toSorted((a, b) => time(b).localeCompare(time(a)))
      const counts: Record<string, number> = {}
      for (const { boardId } of all)
        counts[boardId] = (counts[boardId] ?? 0) + 1
      const board = url.searchParams.get('board')
      const found = all.filter(({ boardId }) => !board || boardId === board)
      const { items, page, pageSize } = pageOf(found, url, 20)
      return json({
        counts,
        page,
        pageSize,
        reviews: items.map((post) => {
          const { endsOn, publishAt, title } = post.apart ?? post
          return {
            boardId: post.boardId,
            endsOn,
            id: post.id,
            kind: post.apart ? 'edit' : 'new',
            number: post.number,
            publishAt,
            review: post.review,
            scheduledAt:
              statusOf(post, today()) === 'scheduled' ? post.publishedAt : null,
            title,
          }
        }),
        total: found.length,
      })
    }
    const answer = {
      decided: [] as string[],
      gone: [] as string[],
      own: [] as string[],
      unfinished: [] as string[],
    }
    const now = new Date().toISOString()
    const asked = (body.reviews ?? []) as { id: string; requestedAt: string }[]
    for (const { id, requestedAt } of asked) {
      const post = posts.find((other) => other.id === id)
      const review = post?.review
      if (!post || review?.requestedAt !== requestedAt) answer.gone.push(id)
      else if (review.state !== 'requested') answer.gone.push(id)
      else if (review.requestedBy === ME) answer.own.push(id)
      else {
        answer.decided.push(id)
        if (path.endsWith('/reject')) {
          post.review = {
            ...review,
            decidedAt: now,
            decidedBy: ME,
            reason: String(body.reason),
            state: 'rejected',
          }
          continue
        }
        delete post.review
        post.approval = { at: now, by: ME }
        if (post.status === 'published') finish(post)
        else {
          const planned = post.publishAt && post.publishAt > now
          Object.assign(post, {
            firstPublishedAt: post.firstPublishedAt ?? now,
            firstPublishedBy: post.firstPublishedBy ?? ME,
            publishAt: planned ? post.publishAt : null,
            publishedAt: planned ? post.publishAt : now,
            status: 'published',
          })
        }
      }
    }
    return json(answer)
  }

  /**
   * Saves a change where visitors do not see it yet, as the server does while someone
   * has to approve it. The content is a post of its own until then.
   */
  const answerApart = (
    post: DemoPost,
    { body, method, path, url }: DemoRequest,
  ) => {
    const fresh = !post.apart
    const apart = (post.apart ??= {
      ...structuredClone(post),
      status: 'draft',
    })
    const known = JSON.stringify(versionOf(post))
    const options = optionsOf(apart, body)
    const answer = answerContent(
      [apart],
      POSTS_API,
      path,
      method,
      body,
      url,
      () => '',
      languages(),
    )
    if (!answer) return null
    if (method === 'PUT' && !path.includes('/translations/')) {
      if (
        post.status === 'published' &&
        statusOf(post, today()) !== 'scheduled'
      ) {
        options.publishAt = post.publishAt
      }
      choose(apart, options)
      apart.updatedAt = new Date().toISOString()
      apart.updatedBy = ME
    }
    if (fresh && JSON.stringify(versionOf(apart)) === known) delete post.apart
    if (!boardOf(post)?.approvalEnabled && method === 'PUT') finish(post)
    return path.includes('/translations/')
      ? json(answer.body, answer.status)
      : json(whole(post))
  }

  return {
    answer: (request: DemoRequest) => {
      const { body, file, method, path, url } = request
      if (path.startsWith('/api/boards/reviews')) return answerReviews(request)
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
      const step = path.split('/').at(-1) ?? ''
      if (known && ['changes', 'review'].includes(step)) {
        return answerReview(known, method, step)
      }
      const approval = known && boardOf(known)?.approvalEnabled
      if (known && method === 'PUT' && known.review?.state === 'requested') {
        return conflict('IN_REVIEW')
      }
      if (approval && step === 'publish') return conflict('APPROVAL_REQUIRED')
      const options = known && optionsOf(known.apart ?? known, body)
      if (known && options) {
        const status = statusOf(known, today())
        const last = known.apart ?? known
        const changed =
          options.publishAt !== last.publishAt || options.endsOn !== last.endsOn
        const publishes = path.endsWith('/publish')
        const code = (publishes || changed) && refusalOf(options)
        const over = status === 'published' || status === 'ended'
        if (code && !(over && code === 'PAST_TIME')) return refuse(code)
      }
      if (known && (method === 'GET' || method === 'PUT')) {
        const waits = approval && known.status === 'published'
        if (known.apart || (waits && method === 'PUT')) {
          return answerApart(known, request)
        }
      }
      if (known && (method === 'DELETE' || step === 'unpublish')) {
        takeOver(known)
        delete known.review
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
      posts.forEach((post) => {
        changeDefault(post, from, to)
        if (post.apart) changeDefault(post.apart, from, to)
      }),
    /** Nobody has to approve anything in this board any more. */
    clearReviews: (board: string) => {
      for (const post of posts) if (post.boardId === board) delete post.review
    },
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
    requested: () =>
      posts.filter(({ review }) => review?.state === 'requested').length,
    forget: (categories: string[]) => {
      for (const post of posts) {
        for (const version of [post, post.apart]) {
          if (version?.categoryId && categories.includes(version.categoryId)) {
            version.categoryId = null
          }
        }
      }
    },
  }
}
