import { hasForeign, json } from '@/lib/demo'
import { demoEntries, type DemoEntry, swap } from '@/lib/demo-entries'
import type { Names } from '@/lib/names'
import type { PluginDemo } from '@/lib/plugin-parts'
import { plainText } from '@/lib/rich-text'

import { NO_CATEGORY, type QuestionFields } from './api'

interface Own {
  categoryId: string | null
  public: boolean
}

type Item = DemoEntry<QuestionFields, Own>

const answer = (words: string): QuestionFields => ({
  answer: { html: words && `<p>${words}</p>` },
})
const isBlank = ({ answer: { html } }: QuestionFields) =>
  !plainText({ html }).trim()

export const demo: PluginDemo = (server) => {
  const categories: { id: string; names: Names }[] = [
    { id: 'faq-general', names: { en: 'General', ko: '이용 안내' } },
    { id: 'faq-members', names: { en: 'Members', ko: '회원' } },
    {
      id: 'faq-events',
      names: { en: 'Events & Education', ko: '행사·교육' },
    },
  ]
  const group = ({ categoryId }: Own) => categoryId ?? NO_CATEGORY
  const questions = demoEntries<QuestionFields, Own>(server, {
    begin: () => ({ fields: answer(''), title: '' }),
    collection: 'faq',
    group,
    isShown: (question) => question.public,
    isWritten: ({ fields, title }) => Boolean(title.trim() && !isBlank(fields)),
    label: { en: 'FAQ', ko: 'FAQ' },
    list: 'questions',
    newestFirst: false,
    options: ['categoryId'],
    ownOf: ({ categoryId, public: shown }) => ({
      ...(categoryId !== undefined && {
        categoryId: String(categoryId ?? '') || null,
      }),
      ...(shown !== undefined && { public: shown === true }),
    }),
    restored: ({ categoryId }) => ({
      categoryId: categories.some(({ id }) => id === categoryId)
        ? categoryId
        : null,
      public: false,
    }),
    restoredNote: {
      en: 'Restored the question {name}, which is private. Make it public to show it on the site.',
      ko: '{name} 질문을 비공개로 복원했습니다. 공개를 켜야 사이트에 보입니다.',
    },
    severalNote: {
      en: 'Questions came back private. Make them public to show them on the site.',
      ko: '질문은 비공개로 돌아왔습니다. 공개를 켜야 사이트에 보입니다.',
    },
    source: ({ fields, title }) => [title, fields.answer.html],
    state: (question): { place: number } => ({
      place: inGroup(group(question)).indexOf(question) + 1,
    }),
    words: (fields) => plainText(fields.answer),
  })
  const { make, refused } = questions
  function inGroup(name: string): Item[] {
    return questions.items().filter((one) => group(one) === name)
  }

  questions.fill([
    make(
      'faq-fee',
      '관람료가 있나요?',
      answer(
        '상설 전시는 무료입니다. 특별전은 전시마다 관람료가 다르며, 전시 안내 페이지에서 확인할 수 있습니다.',
      ),
      { categoryId: 'faq-general', public: true },
      {
        fields: answer(
          'The permanent exhibition is free. Special exhibitions have fees of their own, which you can find on the page of each exhibition.',
        ),
        title: 'Is there an admission fee?',
      },
    ),
    make(
      'faq-parking',
      '주차할 수 있나요?',
      answer(
        '본관 지하 주차장을 이용할 수 있습니다. 관람객은 2시간까지 무료입니다.',
      ),
      { categoryId: 'faq-general', public: true },
      {
        fields: answer(
          'You can use the car park below the main building. It is free for visitors for two hours.',
        ),
        title: 'Is there a car park?',
      },
    ),
    make(
      'faq-details',
      '회원 정보는 어디서 바꾸나요?',
      answer('로그인한 뒤 [내 정보]에서 바꿀 수 있습니다.'),
      { categoryId: 'faq-members', public: true },
    ),
    make(
      'faq-groups',
      '단체 관람은 어떻게 신청하나요?',
      answer(
        '20명 이상이면 방문하기 일주일 전까지 단체 관람 신청서를 보내 주세요.',
      ),
      { categoryId: 'faq-events', public: true },
      { complete: false, fields: answer(''), title: 'How can groups visit?' },
    ),
    make('faq-refund', '교육 프로그램 환불 기준이 궁금해요', answer(''), {
      categoryId: 'faq-events',
      public: false,
    }),
  ])

  const categoryOf = (category: (typeof categories)[number]) => ({
    ...category,
    questions: inGroup(category.id).length,
  })
  const allCategories = () => ({
    categories: categories.map(categoryOf),
    uncategorized: inGroup(NO_CATEGORY).length,
  })
  /** By category, and those without one last. */
  const inOrder = () =>
    [...categories.map(({ id }) => id), NO_CATEGORY].flatMap(inGroup)

  const answerCategories = (
    [id, action]: string[],
    method: string,
    body: Record<string, unknown>,
  ) => {
    if (!id && method === 'GET') return json(allCategories())
    if (hasForeign(server, body.names as Names)) {
      return refused('BAD_REQUEST', 400)
    }
    const sent = Object.entries((body.names ?? {}) as Names).map(
      ([code, name]) => [code, name.trim()],
    )
    const named = (names: Names = {}) =>
      Object.fromEntries(
        Object.entries({
          ...names,
          ...(Object.fromEntries(sent) as Names),
        }).filter(([, name]) => name),
      )
    if (!id) {
      const names = named()
      if (categories.some((one) => one.names.ko === names.ko)) {
        return refused('DUPLICATE_CATEGORY')
      }
      const category = { id: `faq-category-${server.next()}`, names }
      categories.push(category)
      return json(categoryOf(category))
    }
    const category = categories.find((one) => one.id === id)
    if (!category) return refused('UNKNOWN_CATEGORY', 404)
    if (action === 'move') {
      const beside = categories.indexOf(category) + (body.up ? -1 : 1)
      swap(categories, category, categories[beside])
      return json(allCategories())
    }
    if (method === 'DELETE') {
      const left = inGroup(id)
      const others = questions.items().filter((one) => !left.includes(one))
      for (const question of left) question.categoryId = null
      questions.fill([...others, ...left])
      categories.splice(categories.indexOf(category), 1)
      return json({ deletedId: id, questions: left.length })
    }
    category.names = named(category.names)
    return json(categoryOf(category))
  }

  return {
    ...questions.answers,
    names: () => categories.map(({ names }) => names),
    answer: (request) => {
      const { body, method, path, url } = request
      if (!/^\/api\/faq(\/|$)/.test(path)) return
      const [id, action] = path.split('/').slice(3)
      if (id === 'categories') {
        return answerCategories(path.split('/').slice(4), method, body)
      }
      const wanted = url.searchParams.get('category')
      const isKnown = (category: unknown) =>
        !category ||
        category === NO_CATEGORY ||
        categories.some((one) => one.id === category)
      if (!isKnown(wanted ?? body.categoryId)) {
        return refused('UNKNOWN_CATEGORY', 404)
      }
      // Visitors never see a question without an answer.
      const saved = questions.items().find((one) => one.id === id)
      const next = { fields: answer(''), ...saved, ...body } as Item
      const writes = method === 'PUT' || method === 'POST'
      if (writes && !action && next.public && isBlank(next.fields)) {
        return json({ code: 'INCOMPLETE', missing: ['answer'] }, 400)
      }
      const search = url.searchParams.get('search')?.toLowerCase() ?? ''
      const incomplete = url.searchParams.get('incomplete')
      return questions.answer(request, {
        found: inOrder().filter(
          (one) =>
            (!wanted || group(one) === wanted) &&
            one.title.toLowerCase().includes(search) &&
            (!incomplete || questions.isIncomplete(one, incomplete)),
        ),
        more: allCategories(),
      })
    },
    records: [
      {
        action: 'settingsChanged',
        actor: 'admin',
        hours: 146,
        kind: 'change',
        name: 'faq.category_changed',
        payload: {
          changes: [{ after: 1, before: 2, key: 'place' }],
          name: '이용 안내',
        },
      },
      {
        action: 'published',
        actor: 'editor',
        hours: 140,
        kind: 'change',
        name: 'content.published',
        payload: { content: { collection: 'faq', title: '관람료가 있나요?' } },
      },
    ],
  }
}
