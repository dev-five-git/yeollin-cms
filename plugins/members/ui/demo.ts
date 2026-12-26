import { daysBefore, eraseDay, todayAt } from '@/lib/days'
import { DEMO_USER, type DemoDisposalKind, json } from '@/lib/demo'
import type { Names } from '@/lib/names'
import type { DemoRecord, DemoRequest, PluginDemo } from '@/lib/plugin-parts'

import type {
  ImportRow,
  MemberDetail,
  MemberFile,
  MemberKind,
  MemberNote,
  MemberPage,
  MemberRestriction,
  MemberRow,
  Service,
} from './api'
import { demoImports } from './demo-imports'
import { demoMails } from './demo-mails'
import { dayAt, type DemoMember, demoPeople } from './demo-people'
import type { KindSetting, MemberService, Settings } from './settings-api'

const ZONE = 'Asia/Seoul'
const refuse = (code: string, status = 400) =>
  json({ code, error: 'The demo refused the request.' }, status)
const now = () => new Date().toISOString()

const maskedName = (name: string) =>
  name.length < 3
    ? `${name[0]}*`
    : `${name[0]}${'*'.repeat(name.length - 2)}${name.at(-1)}`
const maskedEmail = (email: string) => {
  const [name, domain] = email.split('@')
  return `${name.slice(0, 2)}***@${domain}`
}

interface Kind extends MemberKind {
  isDefault: boolean
}
type Asks = 'nothing' | 'optional' | 'required'

export const demo: PluginDemo = (server) => {
  let members = demoPeople()
  let kinds: Kind[] = [
    { id: 'kind-general', isDefault: true, name: '일반', slug: 'general' },
    {
      id: 'kind-organization',
      isDefault: false,
      name: '기관',
      slug: 'organization',
    },
    { id: 'kind-teacher', isDefault: false, name: '교원', slug: 'teacher' },
  ]
  const asks: Record<string, Asks> = {
    'policy-marketing': 'optional',
    'policy-terms': 'required',
  }
  const quiet = new Set<string>()
  const service = (
    name: Service,
    clientId: string | null = null,
  ): MemberService => ({
    callback:
      clientId && `${globalThis.location?.origin}/api/members/oauth/${name}`,
    clientId,
    keyId: null,
    members: 0,
    needsSecret: false,
    savedAt: clientId && `${dayAt(6)}T02:00:00.000Z`,
    savedBy: clientId && DEMO_USER,
    service: name,
    teamId: null,
  })
  let services = [
    service('kakao', 'b3f9a2c7d1e84f0a9c3b5e7d2a6fe21c'),
    service('naver', 'Xk2LpQ7vRz0sTn4aW9Qp'),
    service('google', '104857600123-demo.apps.googleusercontent.com'),
    service('apple'),
  ]

  const gone = ({ name, username }: DemoMember, nameless: string) =>
    `${name ? maskedName(name) : nameless}${username ? ` (${username})` : ''}`
  const disposal: DemoDisposalKind = {
    after: { en: 'after leaving', ko: '탈퇴 후' },
    atOnce: { en: 'Deleted as soon as they leave', ko: '탈퇴하면 바로 파기' },
    endless: null,
    erase: (id) => {
      const before = members.length
      members = members.filter((own) => own.id !== id || !own.eraseOn)
      return before - members.length
    },
    // Everyone who has left has a day.
    foresee: () => ({
      overdue: 0,
      planned: members.filter(({ eraseOn }) => eraseOn).length,
    }),
    from: { en: 'From the day they leave', ko: '탈퇴한 날부터' },
    list: () =>
      members.flatMap((own) => {
        if (!own.eraseOn) return []
        const name = { en: gone(own, 'No name'), ko: gone(own, '이름 없음') }
        return {
          id: own.id,
          items: 1,
          name,
          on: own.eraseOn,
          until: null,
          warning: {
            en: `This deletes the data of ${name.en} before the day (${own.eraseOn}). The history keeps neither the name nor how to reach the person.`,
            ko: `${name.ko} 회원의 정보를 예정일(${own.eraseOn})보다 먼저 파기합니다. 파기 내역에는 이름과 연락처를 남기지 않습니다.`,
          },
        }
      }),
    months: 6,
    name: 'members',
    schedule: () => undefined,
    title: { en: 'Members who left', ko: '탈퇴 회원 정보' },
  }
  /** On which day the data of someone goes who leaves today. */
  const eraseOn = () =>
    disposal.months ? eraseDay(todayAt(ZONE), disposal.months) : null

  const settings = () => server.settings.members as unknown as Settings
  const people = () =>
    Object.fromEntries(
      Object.entries(server.people()).filter(([, name]) => name),
    ) as Record<string, string>
  const names = (document: string): Names =>
    ({
      'policy-marketing': { ko: '마케팅 정보 받기 동의' },
      'policy-terms': { en: 'Terms of service', ko: '이용약관' },
    })[document] ?? { ko: document }

  const current = ({ restrictions }: DemoMember) =>
    restrictions.find(({ status }) => status === 'current')
  const rowOf = (own: DemoMember, masked = false): MemberRow => ({
    email: own.email && (masked ? maskedEmail(own.email) : own.email),
    eraseOn: own.eraseOn,
    id: own.id,
    joinedAt: own.joinedAt,
    kindId: own.kindId,
    leftAt: own.left?.at ?? null,
    logins: own.logins.map(({ provider }) => provider),
    name: own.name && (masked ? maskedName(own.name) : own.name),
    password: own.username !== null || own.logins.length === 0,
    phone:
      own.phone &&
      (masked
        ? `${own.phone.slice(0, 3)}-****-${own.phone.slice(-4)}`
        : own.phone),
    signedInAt: own.signedInAt,
    status: own.left ? 'left' : current(own) ? 'restricted' : 'active',
    username: own.username,
  })
  const kindOf = (id: string) =>
    kinds.find((kind) => kind.id === id) ?? kinds[0]
  const file = (found: DemoMember[], masked = false): MemberFile => ({
    kinds,
    members: found.map((own) => rowOf(own, masked)),
    services: true,
    usernames: settings().usernames,
  })
  const record = (
    action: string,
    name: string,
    payload: Record<string, unknown>,
    kind: DemoRecord['kind'] = 'change',
  ): DemoRecord => ({ action, actor: DEMO_USER, hours: 0, kind, name, payload })

  const find = (conditions: Record<string, string> = {}) => {
    const { from, kindId, login, search = '', status, to } = conditions
    const text = search.trim().toLowerCase()
    const digits = text.replace(/[\s-]/g, '')
    return members
      .filter((own) => {
        const row = rowOf(own)
        const joined = todayOf(own.joinedAt)
        return (
          (status ? row.status === status : row.status !== 'left') &&
          (!kindId || own.kindId === kindId) &&
          (!login ||
            (login === 'password'
              ? row.password
              : row.logins.includes(login as Service))) &&
          (!from || joined >= from) &&
          (!to || joined <= to) &&
          (!text ||
            [own.name, own.username, own.email].some((value) =>
              value?.toLowerCase().includes(text),
            ) ||
            (/^\d{4,}$/.test(digits) && own.phone?.endsWith(digits)))
        )
      })
      .sort((a, b) =>
        (b.left?.at ?? b.joinedAt).localeCompare(a.left?.at ?? a.joinedAt),
      )
  }
  const todayOf = (time: string) =>
    new Intl.DateTimeFormat('sv-SE', {
      dateStyle: 'short',
      timeZone: ZONE,
    }).format(new Date(time))

  const detail = (own: DemoMember): MemberDetail => {
    const barred = current(own)
    const inAYear = daysBefore(todayAt(ZONE), -365)
    const agreed = own.consents.some(
      ({ decision, document, version }) =>
        document === 'policy-terms' && decision === 'agreed' && version >= 3,
    )
    return {
      ageCheckedAt: own.ageCheckedAt,
      consents: own.consents.map(({ document, ...consent }) => ({
        ...consent,
        names: names(document),
      })),
      kind: kindOf(own.kindId),
      kinds,
      leaving: own.left
        ? null
        : {
            barredUntil: barred
              ? barred.until && barred.until < inAYear
                ? barred.until
                : inAYear
              : null,
            eraseOn: eraseOn(),
          },
      left: own.left,
      logins: own.logins,
      member: rowOf(own),
      missingConsents:
        agreed || own.left
          ? []
          : [{ names: names('policy-terms'), version: 3 }],
      notes: own.notes,
      people: people(),
      registered: own.registered,
      restrictions: own.restrictions,
    }
  }

  const answerAccounts = (
    { body, method }: DemoRequest,
    [id, action]: string[],
  ) => {
    if (id === 'search') {
      const {
        conditions,
        page = 1,
        pageSize = 20,
      } = body as {
        conditions?: Record<string, string>
        page?: number
        pageSize?: number
      }
      const found = find(conditions)
      const masked = settings().maskList
      const answer: MemberPage = {
        ...file(found.slice((page - 1) * pageSize, page * pageSize), masked),
        any: members.some(({ left }) => !left),
        anyLeft: members.some(({ left }) => left),
        masked,
        page,
        pageSize,
        total: found.length,
      }
      return json(answer)
    }
    if (id === 'export') {
      return json(file(find(body.conditions as Record<string, string>)))
    }
    const own = members.find((one) => one.id === id)
    if (!own) return refuse('UNKNOWN_MEMBER', 404)
    if (action === 'leave' && method === 'POST') {
      if (own.left) return refuse('HAS_LEFT', 409)
      const day = eraseOn()
      // This is how it looks if a service does not answer.
      const stillConnected =
        own.logins.length > 1 ? [own.logins[0].provider] : []
      if (day) {
        own.eraseOn = day
        own.left = {
          at: now(),
          by: DEMO_USER,
          byAdmin: true,
          reason: body.reason as string,
        }
      } else {
        members = members.filter((one) => one !== own)
        server.disposed.unshift({
          actor: DEMO_USER,
          at: now(),
          byItself: false,
          detail: null,
          items: 1,
          kind: disposal.name,
          reason: 'left',
          title: disposal.title,
        })
      }
      return json({
        eraseOn: day,
        stillConnected,
      })
    }
    return json(detail(own))
  }

  const answerRestrictions = (body: DemoRequest['body'], lift: boolean) => {
    if (lift) {
      const own = members.find(({ id }) => id === body.memberId)
      const barred = own && current(own)
      if (!barred) return refuse('NOT_RESTRICTED', 409)
      Object.assign(barred, {
        liftedBy: DEMO_USER,
        status: 'lifted',
        until: todayAt(ZONE),
      })
      return json({ lifted: true })
    }
    const ids = body.ids as string[]
    const chosen = members.filter(
      (own) => ids.includes(own.id) && !own.left && !current(own),
    )
    for (const own of chosen) {
      const barred: MemberRestriction = {
        createdBy: DEMO_USER,
        from: todayAt(ZONE),
        liftedBy: null,
        reason: String(body.reason),
        status: 'current',
        until: (body.until as string | undefined) ?? null,
      }
      own.restrictions.unshift(barred)
    }
    return json({
      restricted: chosen.length,
      skipped: ids.length - chosen.length,
    })
  }

  const answerNotes = ({ body, method }: DemoRequest, id?: string) => {
    if (method === 'POST') {
      const own = members.find((one) => one.id === body.memberId)
      if (!own) return refuse('UNKNOWN_MEMBER', 404)
      const note: MemberNote = {
        author: DEMO_USER,
        createdAt: now(),
        editedAt: null,
        id: server.next(),
        text: String(body.text).trim(),
      }
      own.notes.push(note)
      return json(note)
    }
    const own = members.find(({ notes }) =>
      notes.some((note) => String(note.id) === id),
    )
    const note = own?.notes.find((one) => String(one.id) === id)
    if (!own || !note) return refuse('UNKNOWN_NOTE', 404)
    if (method === 'DELETE') {
      own.notes = own.notes.filter((one) => one !== note)
      return json({ deletedId: note.id })
    }
    Object.assign(note, { editedAt: now(), text: String(body.text).trim() })
    return json(note)
  }

  const shownKinds = () => ({
    kinds: kinds.map((kind): KindSetting => {
      const all = members.filter(({ kindId }) => kindId === kind.id)
      return {
        ...kind,
        inUse: all.length > 0,
        members: all.filter(({ left }) => !left).length,
      }
    }),
  })
  const answerKinds = ({ body, method }: DemoRequest, action?: string) => {
    if (action === 'members') {
      const ids = body.ids as string[]
      const chosen = members.filter(
        (own) =>
          ids.includes(own.id) && !own.left && own.kindId !== body.kindId,
      )
      for (const own of chosen) own.kindId = String(body.kindId)
      return json({
        changed: chosen.length,
        skipped: ids.length - chosen.length,
      })
    }
    if (method === 'PUT') {
      const {
        deleted = [],
        kinds: wanted,
        ordered,
      } = body as {
        deleted?: string[]
        kinds: Partial<Kind>[]
        ordered?: boolean
      }
      if (members.some(({ kindId }) => deleted.includes(kindId))) {
        return refuse('KIND_IN_USE', 409)
      }
      const chosen = wanted.findIndex(({ isDefault }) => isDefault)
      const listed = wanted.map((one, index): Kind => {
        const old = kinds.find(({ id }) => id === one.id)
        return {
          id: old?.id ?? `kind-${server.next()}`,
          isDefault: chosen < 0 ? Boolean(old?.isDefault) : index === chosen,
          name: one.name ?? old?.name ?? '',
          slug: old?.slug ?? one.slug ?? '',
        }
      })
      const rest = kinds
        .filter(({ id }) => !deleted.includes(id))
        .map((kind) => (chosen < 0 ? kind : { ...kind, isDefault: false }))
      kinds = ordered
        ? [
            ...listed,
            ...rest.filter(({ id }) => listed.every((one) => one.id !== id)),
          ]
        : [
            ...rest.map(
              (kind) => listed.find(({ id }) => id === kind.id) ?? kind,
            ),
            ...listed.filter(({ id }) => rest.every((one) => one.id !== id)),
          ]
    }
    return json(shownKinds())
  }

  const answerServices = ({ body, method }: DemoRequest, name?: string) => {
    if (method === 'PUT') {
      services = services.map((own) =>
        own.service === name
          ? {
              ...own,
              callback: `${String(body.origin)}/api/members/oauth/${name}`,
              clientId: String(body.clientId),
              keyId: (body.keyId as string | undefined) ?? null,
              needsSecret: false,
              savedAt: now(),
              savedBy: DEMO_USER,
              teamId: (body.teamId as string | undefined) ?? null,
            }
          : own,
      )
    }
    const active = members.filter(({ left }) => !left)
    return json({
      callbackPath: '/api/members/oauth/',
      passwordMembers: active.filter((own) => rowOf(own).password).length,
      people: people(),
      services: services.map((own) => ({
        ...own,
        members: active.filter(({ logins }) =>
          logins.some(({ provider }) => provider === own.service),
        ).length,
      })),
    })
  }

  const answerDocuments = async (
    { body, method }: DemoRequest,
    [id, version]: string[],
  ) => {
    if (id === 'versions') {
      if (method === 'PATCH') {
        if (body.asksAgain) quiet.delete(version)
        else quiet.add(version)
      }
      return json({ asksAgain: !quiet.has(version) })
    }
    if (method === 'PATCH') {
      if (id === 'policy-terms') return refuse('HAS_ANSWERS', 409)
      asks[id] = body.asks as Asks
    }
    const { policies } = (await (await fetch('/api/policies')).json()) as {
      policies: { id: string; inForce: unknown }[]
    }
    const active = members.filter(({ left }) => !left)
    const documents = policies.map(({ id: kindId, inForce }) => {
      const said = active.filter(({ consents }) =>
        consents.some(({ document }) => document === kindId),
      )
      const agreed = active.filter(({ consents }) =>
        consents.some(
          ({ decision, document }) =>
            document === kindId && decision === 'agreed',
        ),
      )
      return {
        asks: asks[kindId] ?? 'nothing',
        inForce: inForce !== null,
        kindId,
        locked: said.length > 0,
        withoutConsent: active.length - agreed.length,
      }
    })
    return json(
      id
        ? documents.find(({ kindId }) => kindId === id)
        : { documents, members: active.length },
    )
  }

  const register = (rows: ImportRow[]) => {
    members.push(
      ...rows.map((row): DemoMember => ({
        ageCheckedAt: null,
        consents: [],
        email: row.email ?? null,
        eraseOn: null,
        id: `demo${server.next()}${row.line}`,
        joinedAt: now(),
        kindId: kinds.find(({ isDefault }) => isDefault)?.id ?? kinds[0].id,
        left: null,
        logins: [],
        name: row.name ?? null,
        notes: [],
        phone: row.phone?.replace(/\D/g, '') || null,
        registered: true,
        restrictions: [],
        signedInAt: null,
        username: row.username?.toLowerCase() ?? null,
      })),
    )
  }
  const answerImports = demoImports(() => members, register, { json, refuse })

  const [first, second, third] = members
  return {
    answer: (request) => {
      const { body, path } = request
      if (!path.startsWith('/api/members/')) return
      const [part, ...rest] = path.split('/').slice(3)
      switch (part) {
        case 'accounts':
          return answerAccounts(request, rest)
        case 'documents':
          return answerDocuments(request, rest)
        case 'imports':
          return answerImports(request, rest)
        case 'kinds':
          return answerKinds(request, rest[0])
        case 'notes':
          return answerNotes(request, rest[0])
        case 'restrictions':
          return answerRestrictions(body, rest[0] === 'lift')
        case 'services':
          return answerServices(request, rest[0])
      }
    },
    mails: demoMails,
    records: [
      {
        ...record(
          'viewed',
          'members.viewed',
          { memberId: first.id },
          'personal',
        ),
        hours: 3,
      },
      {
        ...record(
          'downloaded',
          'members.exported',
          {
            count: 42,
            from: null,
            kind: '기관',
            login: null,
            reason: 'work',
            reasonDetail: '기관 회원 안내',
            searched: false,
            status: null,
            to: null,
          },
          'personal',
        ),
        hours: 6,
      },
      {
        ...record(
          'deleted',
          'members.ended',
          {
            eraseOn: null,
            memberId: '3f9a2c7b5d1e4f60a8b9c0d1e2f3a4b5',
            reason: '본인 요청',
            stillConnected: ['kakao'],
          },
          'personal',
        ),
        hours: 28,
      },
      {
        ...record(
          'deleted',
          'members.still_connected',
          {
            memberId: '81c4e7a2b6f04d9395d8a1c3e5b7f902',
            stillConnected: ['kakao', 'naver'],
          },
          'personal',
        ),
        actor: null,
        address: null,
        hours: 49,
      },
      {
        ...record('edited', 'members.restricted', {
          memberId: third.id,
          until: dayAt(-29),
        }),
        hours: 25,
      },
      {
        ...record('edited', 'members.kind_changed', {
          changes: [{ after: '기관', before: '일반', key: 'kind' }],
          memberId: second.id,
        }),
        hours: 27,
      },
      {
        ...record('created', 'members.registered', { count: 48, returning: 1 }),
        hours: 52,
      },
    ],
    disposalKinds: [disposal],
    settings: {
      maskList: true,
      passwordSignUp: true,
      resetUrl: 'https://www.example.com/reset-password',
      returnUrls: [
        'https://www.example.com/auth/callback',
        'https://m.example.com/auth/callback',
      ],
      services: ['kakao', 'naver'],
      usernames: 'chosen',
    } satisfies Settings,
    widgets: [
      {
        id: 'members.sign-up-trend',
        note: {
          en: 'Members who left do not count.',
          ko: '탈퇴한 회원은 세지 않습니다.',
        },
        subject: { en: 'Sign-ups', ko: '가입' },
        title: { en: 'Sign-up trend', ko: '가입 추이' },
        unit: { en: 'members', ko: '명' },
      },
    ],
  }
}
