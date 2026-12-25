import type { LanguageState } from '@/lib/content'
import { daysBefore, todayAt } from '@/lib/days'
import { DEMO_USER, hasForeign, json, languagesOf, pageOf } from '@/lib/demo'
import { demoEntries, type DemoEntry } from '@/lib/demo-entries'
import type { Names } from '@/lib/names'
import { asObject } from '@/lib/particles'
import type { DemoRequest, PluginDemo } from '@/lib/plugin-parts'
import { plainText } from '@/lib/rich-text'

import { type PolicyFields, type PolicyStatus, versionAddress } from './api'

interface Kind {
  id: string
  names: Names
  slug: string
}

interface Own {
  author: string
  effectiveOn: string | null
  endedOn: string | null
  kindId: string
  number: number
  /** Languages that visitors had it in when it ended. */
  shownIn: string[]
  /** Whether it has taken effect. */
  started: boolean
}

type Item = DemoEntry<PolicyFields, Own>

const says = (html: string): PolicyFields => ({ body: { html } })
const isWritten = ({ body }: PolicyFields) => Boolean(plainText(body).trim())

const TERMS =
  '<h3>제1조 (목적)</h3><p>이 약관은 한빛문화재단이 운영하는 홈페이지의 회원 가입과 서비스 이용 조건, 절차를 정합니다.</p><h3>제2조 (회원 가입)</h3><p>이용자가 이 약관에 동의하고 가입을 신청하면 회원이 됩니다.</p>'
const TERMS_IN_ENGLISH =
  '<h3>Article 1 (Purpose)</h3><p>These terms set out how to sign up for and use the website of Hanbit Cultural Foundation.</p><h3>Article 2 (Membership)</h3><p>Whoever agrees to these terms and applies becomes a member.</p>'
const PRIVACY =
  '<h3>제1조 (개인정보의 처리 목적)</h3><p>한빛문화재단은 다음의 목적을 위하여 개인정보를 처리합니다. 처리하고 있는 개인정보는 다음의 목적 이외의 용도로는 이용되지 않습니다.</p><h3>제2조 (처리하는 개인정보 항목)</h3><p>회원 가입: 이름, 아이디, 이메일, 휴대폰 번호</p>'
const PRIVACY_IN_ENGLISH =
  '<h3>Article 1 (Purposes of processing)</h3><p>Hanbit Cultural Foundation processes personal information for the purposes below and does not use it for anything else.</p><h3>Article 2 (Items processed)</h3><p>Sign-up: name, ID, email, mobile number</p>'

export const demo: PluginDemo = (server) => {
  let kinds: Kind[] = [
    {
      id: 'policy-terms',
      names: { en: 'Terms of service', ko: '이용약관' },
      slug: 'terms',
    },
    {
      id: 'policy-privacy',
      names: { en: 'Privacy policy', ko: '개인정보처리방침' },
      slug: 'privacy',
    },
    {
      id: 'policy-marketing',
      names: { ko: '마케팅 정보 받기 동의' },
      slug: 'marketing',
    },
  ]
  const site = () =>
    (server.settings.site ?? {}) as {
      defaultLocale?: string
      languages?: { code: string; public: boolean }[]
      timeZone?: string
    }
  const owner = () => site().defaultLocale ?? 'ko'
  const publicIn = () =>
    languagesOf(server).filter(
      (code) =>
        code === owner() ||
        site().languages?.some((one) => one.code === code && one.public),
    )
  const today = () => todayAt(site().timeZone ?? 'Asia/Seoul')
  const called = ({ names }: Kind) =>
    names[owner()] ?? Object.values(names)[0] ?? ''
  const titleOf = (kind: Kind, number: number) => `${called(kind)} v${number}`
  const statusOf = ({ effectiveOn, endedOn, started }: Own): PolicyStatus =>
    endedOn ? 'past' : started ? 'inForce' : effectiveOn ? 'planned' : 'draft'

  const versions = demoEntries<PolicyFields, Own>(server, {
    begin: () => ({ fields: says(''), title: '' }),
    collection: 'policies',
    group: ({ kindId }) => kindId,
    isShown: (own) => statusOf(own) !== 'draft',
    isWritten: ({ fields }) => isWritten(fields),
    label: { en: 'Policies', ko: '약관·방침' },
    list: 'versions',
    named: 'name',
    newestFirst: false,
    options: ['effectiveOn'],
    ownOf: ({ effectiveOn }) =>
      effectiveOn === undefined
        ? {}
        : { effectiveOn: String(effectiveOn ?? '') || null },
    restored: ({ kindId }) => ({
      effectiveOn: null,
      number: nextNumber(kindId),
    }),
    restoredNote: {
      en: 'Restored {name} as a draft. Set the day when it takes effect.',
      ko: '{name} 버전을 작성 중으로 복원했습니다. 시행일을 다시 정하세요.',
    },
    severalNote: {
      en: 'Versions of policies came back as drafts. Set the days when they take effect.',
      ko: '약관 버전은 작성 중으로 돌아왔습니다. 시행일을 다시 정하세요.',
    },
    source: ({ fields }) => fields.body.html,
    state: (item) => ({ status: statusOf(item) }),
    words: ({ body }) => plainText(body),
  })
  const { make, refused } = versions
  const of = (kindId: string): Item[] =>
    versions
      .items()
      .filter((one) => one.kindId === kindId)
      .sort((a, b) => b.number - a.number)
  const started = (kindId: string) => of(kindId).filter((one) => one.started)
  const waiting = (kindId: string) => of(kindId).find((one) => !one.started)
  function nextNumber(kindId: string): number {
    return (started(kindId)[0]?.number ?? 0) + 1
  }
  const statesOf = (item: Item) =>
    (
      versions.answerOf(item) as unknown as {
        languages: { locale: string; state: LanguageState }[]
      }
    ).languages.map((one) =>
      item.endedOn &&
      one.locale === owner() &&
      one.state === 'complete' &&
      !item.shownIn.includes(one.locale)
        ? { ...one, state: 'outdated' as const }
        : one,
    )
  const answerOf = (item: Item) => ({
    ...versions.answerOf(item),
    languages: statesOf(item),
    publicIn: publicIn(),
  })
  const summaryOf = (item?: Item) =>
    item && { ...answerOf(item), fields: undefined }
  const kindOf = (kind: Kind) => ({
    ...kind,
    inForce: summaryOf(started(kind.id).find((one) => !one.endedOn)) ?? null,
    next: summaryOf(waiting(kind.id)) ?? null,
    started: started(kind.id).length,
  })

  /** It takes the place of the one in force. */
  const start = (item: Item) => {
    const last = started(item.kindId).find((one) => !one.endedOn)
    if (last) {
      last.shownIn = statesOf(last)
        .filter(
          ({ locale, state }) =>
            state === 'complete' && publicIn().includes(locale),
        )
        .map(({ locale }) => locale)
      last.endedOn = daysBefore(item.effectiveOn ?? today(), 1)
    }
    item.started = true
  }

  const version = (
    kindId: string,
    number: number,
    [effectiveOn, endedOn]: [effectiveOn: string | null, endedOn?: string],
    korean: string,
    english?: { complete?: boolean; html: string },
    author = DEMO_USER,
  ) => {
    const kind = kinds.find(({ id }) => id === kindId) as Kind
    return make(
      `${kindId}-${number}`,
      titleOf(kind, number),
      says(korean),
      {
        author,
        effectiveOn,
        endedOn: endedOn ?? null,
        kindId,
        number,
        shownIn: endedOn ? ['ko', ...(english ? ['en'] : [])] : [],
        started: number < 4 || kindId === 'policy-privacy' ? number < 5 : false,
      },
      english && {
        complete: english.complete ?? true,
        fields: says(english.html),
      },
    )
  }
  const coming = daysBefore(today(), -45)
  versions.fill([
    version('policy-terms', 1, ['2023-03-01', '2024-02-29'], TERMS),
    version('policy-terms', 2, ['2024-03-01', '2025-05-31'], TERMS, {
      html: TERMS_IN_ENGLISH,
    }),
    version('policy-terms', 3, ['2025-06-01'], TERMS, {
      html: TERMS_IN_ENGLISH,
    }),
    version(
      'policy-terms',
      4,
      [null],
      `${TERMS}<h3>제3조 (회원의 의무)</h3><p>회원은 다른 사람의 정보를 함부로 쓰지 않습니다.</p>`,
    ),
    version('policy-privacy', 1, ['2023-03-01', '2024-08-31'], PRIVACY),
    version('policy-privacy', 2, ['2024-09-01', '2025-05-31'], PRIVACY, {
      html: PRIVACY_IN_ENGLISH,
    }),
    version(
      'policy-privacy',
      3,
      ['2025-06-01', '2026-02-28'],
      PRIVACY,
      { html: PRIVACY_IN_ENGLISH },
      'editor',
    ),
    version('policy-privacy', 4, ['2026-03-01'], PRIVACY, {
      complete: false,
      html: PRIVACY_IN_ENGLISH,
    }),
    version('policy-privacy', 5, [coming], PRIVACY, {
      html: PRIVACY_IN_ENGLISH,
    }),
    version(
      'policy-marketing',
      1,
      ['2025-03-01'],
      '<p>행사와 전시 소식을 이메일로 받습니다.</p>',
      {
        html: '<p>I would like to hear of events and exhibitions by email.</p>',
      },
    ),
  ])

  /** The server says how something comes back that needs a place to go to. */
  const watch = (id: string) => {
    const deleted = server.deleted.find((one) => one.id === id)
    if (!deleted) return
    const { restore } = deleted
    const { kindId } = JSON.parse(kept.get(id) ?? '{}') as { kindId: string }
    deleted.restore = (slug) => {
      const kind = kinds.find((one) => one.id === kindId)
      const gone = server.deleted.find((one) => one.id === kindId)
      if (!kind) {
        return {
          first: gone
            ? {
                id: kindId,
                label: { en: 'Restore the policy', ko: '종류 복원' },
              }
            : null,
          note: {
            en: `${gone?.name} is in the trash as well. The version that was deleted with it comes back too.`,
            ko: `이 버전이 있던 '${gone?.name}' 종류도 휴지통에 있습니다. 종류를 복원하면 함께 지워진 버전도 돌아옵니다.`,
          },
          title: {
            en: 'Restore the policy first',
            ko: '종류를 먼저 복원하세요',
          },
        }
      }
      const other = waiting(kindId)
      if (other) {
        const number = `v${other.number}`
        return {
          first: null,
          note: {
            en: `${called(kind)} already has a version that is not in force yet (${number}). Delete ${number}, or wait until it is in force.`,
            ko: `'${called(kind)}'에 시행 전인 버전(${number})이 이미 있습니다. ${asObject(number)} 지우거나 시행된 뒤에 복원하세요.`,
          },
          open: {
            href: versionAddress(other.id),
            label: { en: `Open ${number}`, ko: `${number} 열기` },
          },
          title: {
            en: 'This version cannot be restored',
            ko: '이 버전은 복원할 수 없습니다',
          },
        }
      }
      const answer = restore(slug)
      const back = versions.items().find((one) => one.id === id)
      if (back) back.title = titleOf(kind, back.number)
      return answer
    }
  }
  /** What the trash does not tell of a version. */
  const kept = new Map<string, string>()

  const answerKinds = (
    id: string | undefined,
    method: string,
    body: DemoRequest['body'],
  ) => {
    if (!id && method === 'GET') return json({ policies: kinds.map(kindOf) })
    if (hasForeign(server, body.names as Names)) {
      return refused('BAD_REQUEST', 400)
    }
    const named = (names: Names = {}) =>
      Object.fromEntries(
        Object.entries({ ...names, ...(body.names as Names) })
          .map(([code, name]) => [code, name.trim()])
          .filter(([, name]) => name),
      ) as Names
    const slug = body.slug as string | undefined
    if (slug && kinds.some((one) => one.id !== id && one.slug === slug)) {
      return refused('DUPLICATE_SLUG')
    }
    if (!id) {
      const kind = {
        id: `policy-${server.next()}`,
        names: named(),
        slug: slug ?? '',
      }
      kinds.push(kind)
      return json(kindOf(kind))
    }
    const kind = kinds.find((one) => one.id === id)
    if (!kind) return refused('UNKNOWN_KIND', 404)
    if (method === 'DELETE') {
      if (started(id).length > 0) return refused('HAS_VERSIONS')
      const own = waiting(id)
      kinds = kinds.filter((one) => one !== kind)
      versions.fill(versions.items().filter((one) => one !== own))
      server.deleted.unshift({
        deletedAt: new Date().toISOString(),
        deletedBy: DEMO_USER,
        id,
        kind: 'policies',
        name: called(kind),
        restore: (other) => {
          const wanted = other ?? kind.slug
          if (kinds.some((one) => one.slug === wanted)) {
            return { slug: wanted, suggestion: `${wanted}-2` }
          }
          kind.slug = wanted
          kind.names[owner()] ??= Object.values(kind.names)[0]
          kinds.push(kind)
          if (own) {
            versions.fill([...versions.items(), { ...own, effectiveOn: null }])
          }
        },
      })
      return json({ deletedId: id })
    }
    if (body.names) kind.names = named(kind.names)
    if (slug) kind.slug = slug
    for (const one of of(id)) one.title = titleOf(kind, one.number)
    return json(kindOf(kind))
  }

  /** What the server would say to a day, if something is wrong with it. */
  const wrongDay = (kindId: string, day: unknown, fields: PolicyFields) => {
    if (!day) return
    if (!isWritten(fields)) {
      return json({ code: 'INCOMPLETE', missing: ['body'] }, 400)
    }
    const last = started(kindId)[0]?.effectiveOn
    if (last && String(day) <= last) return refused('NOT_AFTER_CURRENT', 400)
  }

  const answerVersions = (
    request: DemoRequest,
    [id, action, locale]: string[],
  ) => {
    const { body, method, url } = request
    if (!id && method === 'GET') {
      const before = Number(url.searchParams.get('before') ?? Infinity)
      const found = started(url.searchParams.get('kind') ?? '').filter(
        (one) => one.number < before,
      )
      const { items, page, pageSize } = pageOf(found, url, 20)
      return json({
        page,
        pageSize,
        total: found.length,
        versions: items.map(summaryOf),
      })
    }
    if (!id) {
      const kind = kinds.find((one) => one.id === body.kindId)
      if (!kind) return refused('UNKNOWN_KIND', 404)
      if (waiting(kind.id)) return refused('VERSION_EXISTS')
      const from = versions.items().find((one) => one.id === body.from)
      const fields = (body.fields ?? from?.fields ?? says('')) as PolicyFields
      const wrong = wrongDay(kind.id, body.effectiveOn, fields)
      if (wrong) return wrong
      const number = nextNumber(kind.id)
      const item = make(
        `${kind.id}-${server.next()}`,
        titleOf(kind, number),
        from?.fields ?? fields,
        {
          author: DEMO_USER,
          effectiveOn: null,
          endedOn: null,
          kindId: kind.id,
          number,
          shownIn: [],
          started: false,
        },
      )
      item.sourceRevision = from?.sourceRevision ?? 0
      item.translations = structuredClone(from?.translations ?? {})
      if (from?.endedOn) {
        for (const [code, one] of Object.entries(item.translations)) {
          one.complete &&= from.shownIn.includes(code)
        }
      }
      versions.fill([...versions.items(), item])
      return change(item, { effectiveOn: body.effectiveOn, fields })
    }
    const item = versions.items().find((one) => one.id === id)
    // What is in the trash, or was never there.
    if (!item) return versions.answer(inner(request, [id]))
    if (action === 'translations') {
      const state = statesOf(item).find((one) => one.locale === locale)?.state
      const locked =
        item.endedOn ||
        (item.started &&
          state === 'complete' &&
          publicIn().includes(locale ?? ''))
      if (method === 'PUT' && locked) return refused('IN_FORCE')
      return versions.answer(inner(request, [id, action, locale]))
    }
    if (method === 'GET') return json(answerOf(item))
    if (item.started) return refused('IN_FORCE')
    if (method === 'DELETE') {
      kept.set(id, JSON.stringify({ kindId: item.kindId }))
      const answer = versions.answer(inner(request, [id]))
      watch(id)
      return answer
    }
    const fields = (body.fields ?? item.fields) as PolicyFields
    const wrong = wrongDay(
      item.kindId,
      body.effectiveOn ?? item.effectiveOn,
      fields,
    )
    return wrong ?? change(item, body)
  }
  const change = (item: Item, body: DemoRequest['body']) => {
    versions.answer({
      body,
      file: null,
      method: 'PUT',
      path: `/api/versions/${item.id}`,
      url: new URL('/', location.href),
    })
    if (item.effectiveOn && item.effectiveOn <= today()) start(item)
    return json(answerOf(item))
  }
  /** The rest is the same as for everything that people write in every language. */
  const inner = (request: DemoRequest, parts: string[]): DemoRequest => ({
    ...request,
    path: `/api/versions/${parts.join('/')}`,
  })

  return {
    ...versions.answers,
    answer: (request) => {
      const { body, method, path } = request
      if (!/^\/api\/policies(\/|$)/.test(path)) return
      const [first, ...rest] = path.split('/').slice(3)
      return first === 'versions'
        ? answerVersions(request, rest)
        : answerKinds(first, method, body)
    },
    // Nobody has to translate a version that has ended.
    documents: () => {
      const past = new Set(
        versions.items().flatMap((one) => (one.endedOn ? [one.id] : [])),
      )
      return (versions.answers.documents?.() ?? []).filter(
        ({ id }) => !past.has(id),
      )
    },
    names: () => kinds.map(({ names }) => names),
    records: [
      {
        action: 'settingsChanged',
        actor: 'admin',
        hours: 150,
        kind: 'change',
        name: 'policies.version_dated',
        payload: {
          changes: [{ after: coming, before: null, key: 'effectiveOn' }],
          name: '개인정보처리방침 v5',
        },
      },
    ],
    trashKinds: [
      {
        name: 'policies',
        title: { en: 'Kinds of policies', ko: '약관·방침 종류' },
      },
      ...(versions.answers.trashKinds ?? []),
    ],
  }
}
