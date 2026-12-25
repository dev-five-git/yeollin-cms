import { daysAgo, DEMO_USER, json } from '@/lib/demo'
import type { Names } from '@/lib/names'
import type { PluginDemo } from '@/lib/plugin-parts'

import type { Board, BoardChanges, Category } from './api'
import { draftOf } from './board-draft'
import { demoPosts, plannedAt } from './posts-demo'

const category = (id: string, ko: string, en: string, posts: number) => ({
  id,
  names: { en, ko },
  posts,
})

const board = (
  id: string,
  names: Names,
  posts: number,
  more: Partial<Board> = {},
): Board => ({
  approvalEnabled: false,
  attachmentMaxMb: 10,
  attachmentsEnabled: true,
  categories: [],
  categoriesEnabled: false,
  id: `board-${id}`,
  inMenu: true,
  names,
  oldSlugs: [],
  periodsEnabled: false,
  pinningEnabled: true,
  posts,
  public: true,
  publishedPosts: posts,
  reviewPosts: 0,
  slug: id,
  ...more,
})

const BOARD = { en: 'Board', ko: '게시판' }
const POSTS = { en: 'posts', ko: '건' }

const called = (names: Names) => {
  const any = names.ko ?? Object.values(names)[0] ?? ''
  return { en: names.en ?? any, ko: any }
}

export const demo: PluginDemo = (server) => {
  let boards = [
    board('notice', { en: 'Notices', ko: '공지사항' }, 128, {
      approvalEnabled: true,
      categories: [
        category('notice', '공지', 'Notice', 86),
        category('event', '행사', 'Event', 30),
        category('careers', '채용', 'Careers', 12),
      ],
      categoriesEnabled: true,
      periodsEnabled: true,
      publishedPosts: 96,
      reviewPosts: 5,
    }),
    board('press', { en: 'Press releases', ko: '보도자료' }, 46, {
      approvalEnabled: true,
      oldSlugs: [{ slug: 'news', usedUntil: daysAgo(30) }],
    }),
    board('careers', { en: 'Jobs', ko: '채용 공고' }, 12),
    board('library', { en: 'Library', ko: '자료실' }, 87, {
      categories: ['서식', '보고서', '교육', '홍보', '기타'].map(
        (ko, index) => ({
          id: `library-${index}`,
          names: { ko },
          posts: [21, 30, 18, 12, 6][index],
        }),
      ),
      categoriesEnabled: true,
      inMenu: false,
    }),
    board('internal', { ko: '내부 게시판' }, 9, {
      approvalEnabled: true,
      inMenu: false,
      public: false,
      publishedPosts: 0,
    }),
  ]

  const posts = demoPosts(server, () => boards)
  const { counted } = posts

  const isTaken = (slug: string, id?: string) =>
    boards.some((other) => other.id !== id && other.slug === slug)
  const problemOf = ({ slug }: BoardChanges, id?: string) => {
    if (slug === undefined) return undefined
    if (isTaken(slug, id)) return { code: 'DUPLICATE_SLUG' }
    const owner = boards.find(
      (other) =>
        other.id !== id && other.oldSlugs.some((old) => old.slug === slug),
    )
    return owner && { code: 'OLD_SLUG', usedBy: owner.names.ko }
  }

  const named = (names: Names, changes: Names = {}) =>
    Object.fromEntries(
      Object.entries({ ...names, ...changes }).filter(([, name]) => name),
    )

  const categoriesOf = (
    { categories }: Board,
    {
      addCategories = [],
      categoryOrder = [],
      removeCategories = [],
      renameCategories = {},
    }: BoardChanges,
  ) => {
    const place = (key: string) => {
      const index = categoryOrder.indexOf(key)
      return index < 0 ? categoryOrder.length : index
    }
    return [
      ...categories
        .filter(({ id }) => !removeCategories.includes(id))
        .map((one): [string, Category] => [
          one.id,
          { ...one, names: named(one.names, renameCategories[one.id]) },
        ]),
      ...addCategories.map(({ key, names }): [string, Category] => [
        key,
        { id: `category-${server.next()}`, names, posts: 0 },
      ]),
    ]
      .sort(([a], [b]) => place(a) - place(b))
      .map(([, one]) => one)
  }

  const changed = (before: Board, changes: BoardChanges): Board => {
    const {
      addCategories: _added,
      categoryOrder: _order,
      names,
      rememberOldSlug,
      removeCategories: _removed,
      removeOldSlugs = [],
      renameCategories: _renamed,
      ...rest
    } = changes
    const moved = rest.slug !== undefined && rest.slug !== before.slug
    return {
      ...before,
      ...rest,
      categories: categoriesOf(before, changes),
      names: named(before.names, names),
      oldSlugs: [
        ...(moved && rememberOldSlug
          ? [{ slug: before.slug, usedUntil: new Date().toISOString() }]
          : []),
        ...before.oldSlugs,
      ].filter(
        ({ slug }) => slug !== rest.slug && !removeOldSlugs.includes(slug),
      ),
    }
  }

  const discard = (item: Board) => {
    boards = boards.filter((other) => other !== item)
    const bringBack = posts.discardAll(item.id)
    if (!server.keepsDeleted()) return
    server.deleted.unshift({
      deletedAt: new Date().toISOString(),
      deletedBy: DEMO_USER,
      id: item.id,
      kind: 'boards',
      name: item.names.ko,
      restore: (slug = item.slug) => {
        if (problemOf({ slug })) {
          let number = 2
          while (problemOf({ slug: `${slug}-${number}` })) number += 1
          return { slug, suggestion: `${slug}-${number}` }
        }
        boards = [
          ...boards,
          { ...item, public: false, publishedPosts: 0, slug },
        ]
        bringBack()
      },
    })
  }

  return {
    answer: (request) => {
      const { body, method, path } = request
      if (/^\/api\/boards\/(attachments|posts|reviews)(\/|$)/.test(path)) {
        return posts.answer(request)
      }
      const [, id, position] =
        path.match(/^\/api\/boards(?:\/([^/]+))?(\/position)?$/) ?? []
      if (!/^\/api\/boards(\/|$)/.test(path) || id === 'settings') return null
      if (!id) {
        if (method === 'GET') return json({ boards: boards.map(counted) })
        const problem = problemOf(body)
        if (problem) return json({ ...problem, error: problem.code }, 409)
        const blank = board(`${server.next()}`, {}, 0, {
          attachmentMaxMb: Number(draftOf().attachmentMaxMb),
        })
        boards = [...boards, changed(blank, body)]
        return json(counted(boards.at(-1)!))
      }
      const found = boards.find((other) => other.id === id)
      if (!found) {
        return json({ code: 'NOT_FOUND', error: 'Board not found' }, 404)
      }
      if (position) {
        const others = boards.filter((other) => other !== found)
        const place =
          others.findIndex((other) => other.id === (body.after ?? '')) + 1
        boards = others.toSpliced(place, 0, found)
        return json({ boards: boards.map(counted) })
      }
      if (method === 'GET') return json(counted(found))
      if (method === 'DELETE') {
        discard(found)
        return json({ deletedId: id })
      }
      const problem = problemOf(body, id)
      if (problem) return json({ ...problem, error: problem.code }, 409)
      const after = changed(found, body)
      posts.forget((body as BoardChanges).removeCategories ?? [])
      if (!after.approvalEnabled) posts.clearReviews(id)
      boards = boards.map((other) => (other === found ? after : other))
      return json(counted(after))
    },
    changeDefaultLanguage: posts.changeDefaultLanguage,
    documents: posts.documents,
    names: () =>
      boards.flatMap(({ categories, names }) => [
        names,
        ...categories.map((category) => category.names),
      ]),
    shortcutHelp: {
      en: 'A new board brings “New post in …”, which is off at first and goes with the board.',
      ko: '게시판을 만들면 ‘○○ 새 글 쓰기’가 꺼진 채 생기고, 게시판을 지우면 함께 사라집니다.',
    },
    shortcuts: () =>
      boards.map(({ id, names, slug }) => {
        const owner = called(names)
        return {
          address: `/boards?board=${slug}&edit=new`,
          id: `boards.new-post.${id}`,
          kind: BOARD,
          name: {
            en: `New post in ${owner.en}`,
            ko: `${owner.ko} 새 글 쓰기`,
          },
          owner,
        }
      }),
    widgets: [
      {
        data: () => ({ note: null, value: posts.requested() }),
        id: 'boards.review-requests',
        offered: () => boards.some(({ approvalEnabled }) => approvalEnabled),
        path: '/boards/approvals',
        title: { en: 'Posts to approve', ko: '검토 요청 글' },
        unit: POSTS,
      },
      {
        id: 'boards.post-trend',
        note: {
          en: 'Posts that were taken down or deleted do not count.',
          ko: '내리거나 지운 글은 세지 않습니다.',
        },
        parts: () => ({
          items: boards.map(({ id, names }) => ({ id, name: called(names) })),
          title: BOARD,
        }),
        subject: { en: 'Posts', ko: '글' },
        title: { en: 'Post trend', ko: '글 추이' },
        unit: POSTS,
      },
    ],
    records: [
      {
        action: 'reviewRequested',
        actor: 'seojun',
        hours: 1,
        kind: 'change',
        name: 'boards.review_requested',
        payload: {
          board: 'notice',
          number: 125,
          title: '2026 하반기 채용 공고',
        },
        subject: '2026 하반기 채용 공고',
      },
      {
        action: 'rejected',
        actor: 'editor',
        hours: 2,
        kind: 'change',
        name: 'boards.review_rejected',
        payload: {
          board: 'press',
          number: 172,
          reason: '게시판 양식에 맞게 제목과 첨부 파일을 고쳐 주세요.',
          title: '보도자료: 겨울 특별전',
        },
        subject: '보도자료: 겨울 특별전',
      },
      {
        action: 'published',
        actor: 'editor',
        hours: 3,
        kind: 'change',
        name: 'content.published',
        payload: {
          content: {
            collection: 'posts',
            own: { address: { board: 'notice', number: 127 } },
            publishedAt: plannedAt(),
            title: '연말 휴관 안내',
          },
        },
        subject: '연말 휴관 안내',
      },
      {
        action: 'edited',
        actor: DEMO_USER,
        address: '203.0.113.24',
        hours: 7,
        kind: 'change',
        name: 'boards.changed',
        payload: {
          changes: [{ after: true, before: false, key: 'approvalEnabled' }],
          name: '보도자료',
        },
        subject: '보도자료',
      },
    ],
    trashKinds: [
      {
        losses: posts.losses,
        name: 'boards',
        restoredNote: {
          en: 'Restored the board {name}, which is private. You can make it public in its settings.',
          ko: '{name} 게시판을 비공개로 복원했습니다. 게시판 설정에서 공개로 바꿀 수 있습니다.',
        },
        severalNote: {
          en: 'Boards came back private. You can make them public in their settings.',
          ko: '게시판은 비공개로 돌아왔습니다. 게시판 설정에서 공개로 바꿀 수 있습니다.',
        },
        slugNote: {
          en: 'Another board uses the slug {slug}. With a new one, this board comes back private.',
          ko: "'{slug}' 주소 이름을 다른 게시판이 쓰고 있습니다. 새 주소 이름으로 복원하면 비공개로 돌아옵니다.",
        },
        title: { en: 'Boards', ko: '게시판' },
      },
      { name: 'content.posts', title: { en: 'Posts', ko: '게시판 글' } },
    ],
  }
}
