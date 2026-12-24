import { rangeKey } from './address-range'
import type { Administrator, Role } from './administrators'
import type { Shortcut } from './dashboard'
import { answerAudit, demoRecords } from './mock-audit'
import {
  answerContent,
  DEMO_LANGUAGES,
  demoEntries,
  type DemoEntry,
} from './mock-content'
import { answerSubmissions, demoForms, demoSubmissions } from './mock-forms'
import {
  answerTrash,
  type DemoTrash,
  demoTrash,
  discardedEntry,
  discardedMedia,
} from './mock-trash'
import type { SecuritySettings } from './security'
import { withChanges } from './settings'

interface DemoState {
  hiddenMenus: string[]
  auditEvents: ReturnType<typeof demoRecords>
  contentEntries: DemoEntry[]
  deliveries: Array<Record<string, unknown>>
  forms: Array<Record<string, unknown>>
  media: Array<Record<string, unknown>>
  memos: Array<Record<string, unknown>>
  otpEnabledAt: string | null
  redirects: Array<Record<string, unknown>>
  /** Usernames of deleted accounts. */
  retired: string[]
  security: SecuritySettings
  settings: Record<string, Record<string, unknown>>
  submissions: Record<string, Array<Record<string, unknown>>>
  trash: DemoTrash[]
  users: Administrator[]
  webhooks: Array<Record<string, unknown>>
}

const DEMO_NOW = '2026-09-01T04:30:00.000Z'
const DEMO_RECOVERY_CODES = [
  '7KQ2-M9XA',
  'P4ND-8WZL',
  'J3RT-6YVC',
  'B8HE-2QMU',
  'X5LS-9KDF',
  'N7WC-3PAR',
  'F2YB-7TGE',
  'R9MV-4HXN',
  'D6QJ-5ZSK',
  'H3TP-8LCW',
]
const DEMO_PASSWORD = 'k7dm-2xqe-9rtb-hw4n'
const DEMO_BASE_PATH = import.meta.env.VITE_YEOLLIN_BASE_PATH ?? ''

const DEMO_PDF = `%PDF-1.4
1 0 obj<</Type/Catalog/Pages 2 0 R>>endobj
2 0 obj<</Type/Pages/Kids[3 0 R]/Count 1>>endobj
3 0 obj<</Type/Page/Parent 2 0 R/MediaBox[0 0 595 842]/Contents 4 0 R/Resources<</Font<</F1 5 0 R>>>>>>endobj
4 0 obj<</Length 49>>stream
BT /F1 24 Tf 72 720 Td (Yeollin CMS demo file) Tj ET
endstream endobj
5 0 obj<</Type/Font/Subtype/Type1/BaseFont/Helvetica>>endobj
trailer<</Root 1 0 R>>`

let installed = false
let sequence = 100
let state = createDemoState()

function id(prefix: string): string {
  sequence += 1
  return `${prefix}-${sequence}`
}

function imageData(label: string, start: string, end: string): string {
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="960" height="640" viewBox="0 0 960 640"><defs><linearGradient id="g" x1="0" y1="0" x2="1" y2="1"><stop stop-color="${start}"/><stop offset="1" stop-color="${end}"/></linearGradient></defs><rect width="960" height="640" rx="48" fill="url(#g)"/><circle cx="760" cy="150" r="110" fill="white" opacity=".16"/><circle cx="170" cy="520" r="180" fill="white" opacity=".1"/><text x="64" y="560" fill="white" font-family="system-ui,sans-serif" font-size="54" font-weight="700">${label}</text></svg>`
  return demoFile(svg, 'image/svg+xml')
}

/** An address that opens in a new tab, which `data:` does not. */
function demoFile(content: string, type: string) {
  return import.meta.env.VITE_YEOLLIN_DEMO === 'true'
    ? URL.createObjectURL(new Blob([content], { type }))
    : ''
}

function demoMedia() {
  const file = (
    digit: string,
    originalName: string,
    mimeType: string,
    sizeBytes: number,
    createdAt: string,
    url: string,
    altText = '',
  ) => ({
    altText,
    createdAt,
    id: digit.repeat(32),
    mimeType,
    originalName,
    reference: `media:${digit.repeat(32)}`,
    sizeBytes,
    uploadedBy: digit === '2' ? 'editor' : 'admin',
    url,
  })
  return [
    file(
      '1',
      '본관 전경.jpg',
      'image/jpeg',
      1_258_291,
      '2026-08-31T23:10:00.000Z',
      imageData('OPEN CMS', '#0070f3', '#7c3aed'),
      '한빛문화재단 본관 건물 정면',
    ),
    file(
      '2',
      '전시실 2층.jpg',
      'image/jpeg',
      1_003_520,
      '2026-08-30T07:40:00.000Z',
      imageData('GALLERY', '#0f766e', '#06b6d4'),
    ),
    file(
      '3',
      '2026 사업계획서.pdf',
      'application/pdf',
      3_565_158,
      '2026-08-28T02:00:00.000Z',
      demoFile(DEMO_PDF, 'application/pdf'),
    ),
    file(
      '4',
      '방문 신청서.hwpx',
      'application/hwp+zip',
      98_304,
      '2026-08-27T02:00:00.000Z',
      demoFile('Yeollin CMS demo file', 'application/hwp+zip'),
    ),
    file(
      '5',
      '행사 포스터.png',
      'image/png',
      2_726_297,
      '2026-08-25T02:00:00.000Z',
      imageData('FESTIVAL', '#b45309', '#db2777'),
    ),
  ]
}

/** Someone who never signed in still has a temporary password. */
function demoAdministrator(
  id: number,
  username: string,
  name: string,
  role: Role,
  lastSignInAt: string | null = null,
): Administrator {
  return {
    id,
    lastSignInAt,
    name,
    otpEnabled: false,
    role,
    temporaryPasswordUntil: lastSignInAt ? null : inSevenDays(),
    username,
  }
}

function inSevenDays() {
  return new Date(Date.now() + 7 * 86_400_000).toISOString()
}

/**
 * Accounts as the server knows them. Two-step verification of the person who
 * tries the demo is kept apart.
 */
function demoAdministrators() {
  return state.users.map((user) =>
    user.id === 1 ? { ...user, otpEnabled: Boolean(state.otpEnabledAt) } : user,
  )
}

function createDemoState(): DemoState {
  return {
    auditEvents: demoRecords(),
    hiddenMenus: [],
    contentEntries: demoEntries(),
    deliveries: [
      {
        attempts: 1,
        createdAt: '2026-09-01T04:18:01.000Z',
        deliveredAt: '2026-09-01T04:18:02.000Z',
        eventId: 14,
        eventName: 'content.published',
        id: 'delivery-1',
        lastError: null,
        maxAttempts: 5,
        responseStatus: 204,
        status: 'delivered',
        updatedAt: '2026-09-01T04:18:02.000Z',
        webhookId: 'webhook-1',
      },
      {
        attempts: 3,
        createdAt: '2026-09-01T03:42:01.000Z',
        deliveredAt: null,
        eventId: 12,
        eventName: 'media.uploaded',
        id: 'delivery-2',
        lastError: 'The demo endpoint returned HTTP 503.',
        maxAttempts: 5,
        responseStatus: 503,
        status: 'dead_letter',
        updatedAt: '2026-09-01T03:45:01.000Z',
        webhookId: 'webhook-1',
      },
    ],
    forms: demoForms(),
    media: demoMedia(),
    memos: [
      {
        content:
          'The GitHub Pages demo runs entirely in the browser. Try creating, editing, and deleting this memo.',
        createdAt: '2026-09-01T02:10:00.000Z',
        id: 1,
        title: 'Welcome to the interactive demo',
        updatedAt: '2026-09-01T02:10:00.000Z',
      },
      {
        content:
          'Plugins package Axum routes and vinext UI together in one Rust crate.',
        createdAt: '2026-08-31T09:20:00.000Z',
        id: 2,
        title: 'Plugin architecture',
        updatedAt: '2026-08-31T09:20:00.000Z',
      },
    ],
    otpEnabledAt: null,
    redirects: [
      {
        createdAt: '2026-08-29T04:00:00.000Z',
        createdBy: 'admin',
        destinationPath: '/welcome-to-yeollin',
        enabled: true,
        id: 'redirect-1',
        sourcePath: '/getting-started',
        updatedAt: '2026-08-29T04:00:00.000Z',
      },
      {
        createdAt: '2026-08-30T05:00:00.000Z',
        createdBy: 'admin',
        destinationPath: 'https://github.com/dev-five-git/yeollin-cms',
        enabled: false,
        id: 'redirect-2',
        sourcePath: '/source',
        updatedAt: '2026-08-31T05:00:00.000Z',
      },
    ],
    retired: [],
    security: {
      allowedAddresses: [
        { note: '본사 사무실', range: '203.0.113.0/24' },
        { note: '전산실 고정 IP', range: '198.51.100.17' },
        { note: '외주 유지보수 업체', range: '192.0.2.45' },
      ],
      idleMinutes: 30,
      limitAddresses: true,
      lockMinutes: 5,
      maxFailures: 5,
      requireOtp: false,
    },
    settings: {
      '/api/audit-log/settings': { accessYears: 1, changeYears: 3 },
      '/api/dashboard/settings': { shortcuts: [], widgets: [] },
      '/api/example-plugin/settings': {
        homepageMessage: 'Welcome to the Yeollin CMS demo',
        maintenanceMode: false,
      },
      '/api/site/settings': {
        defaultLocale: 'ko',
        languages: [{ code: 'en', public: true }],
        name: '',
        timeZone: 'Asia/Seoul',
      },
      '/api/media/settings': {
        altTextRequired: true,
        maxDocumentMegabytes: 20,
        maxUploadMegabytes: 5,
      },
    },
    submissions: demoSubmissions(),
    trash: demoTrash(),
    users: [
      demoAdministrator(1, 'admin', '김하늘', 'admin', DEMO_NOW),
      {
        ...demoAdministrator(
          2,
          'editor',
          '이도윤',
          'admin',
          '2026-09-01T00:12:00.000Z',
        ),
        otpEnabled: true,
      },
      demoAdministrator(3, 'seojun', '박서준', 'user', '2026-08-31T08:03:00Z'),
      demoAdministrator(4, 'parkjy', '박지영', 'user'),
    ],
    webhooks: [
      {
        allowPrivateNetworks: false,
        createdAt: '2026-08-26T03:00:00.000Z',
        enabled: true,
        eventNames: ['content.published', 'media.uploaded'],
        hasSecret: true,
        id: 'webhook-1',
        name: 'Editorial automation',
        timeoutSeconds: 5,
        updatedAt: '2026-08-31T08:20:00.000Z',
        url: 'https://example.com/hooks/yeollin',
      },
    ],
  }
}

function json(value: unknown, status = 200): Response {
  return new Response(JSON.stringify(value), {
    headers: { 'Content-Type': 'application/json' },
    status,
  })
}

function bodyOf(init?: RequestInit): Record<string, unknown> {
  if (typeof init?.body !== 'string') return {}
  try {
    const value = JSON.parse(init.body) as unknown
    return typeof value === 'object' && value !== null
      ? (value as Record<string, unknown>)
      : {}
  } catch {
    return {}
  }
}

function pageOf<T>(items: T[], url: URL, defaultPageSize: number) {
  const page = Math.max(1, Number(url.searchParams.get('page') ?? 1))
  const pageSize = Math.max(
    1,
    Number(url.searchParams.get('pageSize') ?? defaultPageSize),
  )
  const start = (page - 1) * pageSize
  return { items: items.slice(start, start + pageSize), page, pageSize }
}

/** Everyone who tries the demo is at this address. */
const DEMO_ADDRESS = '203.0.113.24'

function handleSecurity(path: string, method: string, init?: RequestInit) {
  if (path !== '/api/auth/security') return null
  if (method === 'PATCH') {
    const { lockMeOut, settings: changes } = bodyOf(init) as {
      lockMeOut: boolean
      settings: Record<string, unknown>
    }
    const settings = withChanges(state.security, changes)
    if (settings.limitAddresses && settings.allowedAddresses.length === 0) {
      return json({ code: 'NO_ALLOWED_ADDRESS' }, 400)
    }
    const allowed = settings.allowedAddresses.some(({ range }) =>
      rangeKey(DEMO_ADDRESS)?.startsWith(rangeKey(range) ?? '-'),
    )
    if (settings.limitAddresses && !allowed && !lockMeOut) {
      return json({ code: 'OWN_ADDRESS_NOT_ALLOWED' }, 409)
    }
    state.security = settings
  }
  return json({
    accountsWithoutOtp: demoAdministrators().filter(
      ({ otpEnabled }) => !otpEnabled,
    ).length,
    settings: state.security,
    yourAddress: DEMO_ADDRESS,
  })
}

function handleUsers(path: string, method: string, init?: RequestInit) {
  if (path === '/api/auth/login' && method === 'POST') {
    return json({
      access_token: 'yeollin-demo-access-token',
      expires_in: 3600,
      refresh_token: 'yeollin-demo-refresh-token',
    })
  }
  if (path === '/api/auth/setup' && method === 'GET') {
    return json({ required: false })
  }
  if (path === '/api/site/public' && method === 'GET') {
    return json(state.settings['/api/site/settings'])
  }
  if (path === '/api/site/languages') return json(DEMO_LANGUAGES)
  if (path === '/api/auth/me' && method === 'GET') {
    return json({
      locale: null,
      name: state.users[0].name,
      otpEnabledAt: state.otpEnabledAt,
      otpRequired: state.security.requireOtp,
      role: 'admin',
      username: 'admin',
    })
  }
  if (path.startsWith('/api/auth/names/') && method === 'GET') {
    const known = state.users.find(
      ({ username }) => username === path.split('/').at(-1),
    )
    return json({ name: known?.name ?? null })
  }
  if (path === '/api/auth/otp/start' && method === 'POST') {
    return json({ enrollment: 'demo', secret: 'JBSWY3DPEHPK3PXP' })
  }
  if (path === '/api/auth/otp' && method === 'POST') {
    state.otpEnabledAt = new Date().toISOString()
    return json({ recoveryCodes: DEMO_RECOVERY_CODES })
  }
  if (path === '/api/auth/otp/disable' && method === 'POST') {
    state.otpEnabledAt = null
    return json({ role: 'admin', username: 'admin' })
  }
  if (path === '/api/auth/me' && method === 'PATCH') {
    const body = bodyOf(init)
    if (typeof body.name === 'string') state.users[0].name = body.name
    return json({
      ...body,
      name: state.users[0].name,
      otpEnabledAt: state.otpEnabledAt,
      role: 'admin',
      username: 'admin',
    })
  }
  if (path === '/api/auth/password' && method === 'POST') {
    return json({
      access_token: 'yeollin-demo-access-token',
      expires_in: 3600,
      refresh_token: 'yeollin-demo-refresh-token',
    })
  }
  if (path === '/api/auth/users' && method === 'GET') {
    return json({ total: state.users.length, users: demoAdministrators() })
  }
  if (path === '/api/auth/users' && method === 'POST') {
    const body = bodyOf(init) as Pick<
      Administrator,
      'name' | 'role' | 'username'
    >
    const username = body.username.trim().toLowerCase()
    if (state.users.some((entry) => entry.username === username)) {
      return json({ code: 'USERNAME_TAKEN' }, 409)
    }
    if (state.retired.includes(username)) {
      return json({ code: 'USERNAME_RETIRED' }, 409)
    }
    sequence += 1
    const user = demoAdministrator(
      sequence,
      username,
      body.name ?? '',
      body.role,
    )
    state.users.push(user)
    return json({ temporaryPassword: DEMO_PASSWORD, user })
  }
  const match = path.match(/^\/api\/auth\/users\/(\d+)(\/password|\/otp)?$/)
  if (!match) return null
  const user = state.users.find((entry) => entry.id === Number(match[1]))
  if (!user) return json({ error: 'User not found.' }, 404)
  if (match[2] === '/password') {
    user.temporaryPasswordUntil = inSevenDays()
    return json({ temporaryPassword: DEMO_PASSWORD, user })
  }
  if (match[2] === '/otp') user.otpEnabled = false
  else if (method === 'PATCH') Object.assign(user, bodyOf(init))
  else if (method === 'DELETE') {
    state.users = state.users.filter((item) => item !== user)
    state.retired.push(user.username)
  }
  return json(user)
}

interface DemoArrangement {
  shortcuts?: Shortcut[]
  widgets?: Array<{ id: string; shown: boolean }>
}

const DEMO_WIDGETS = [
  {
    data: () => ({
      note: { en: 'Received today', ko: '오늘 접수' },
      value: 7,
    }),
    id: 'forms.new-responses',
    kind: 'number',
    path: '/forms/submissions?days=1',
    plugin: 'forms',
    title: { en: 'New form responses', ko: '새 폼 응답' },
    unit: { en: 'responses', ko: '건' },
  },
  {
    data: () => ({
      note: null,
      value: state.contentEntries.filter((entry) => entry.status === 'draft')
        .length,
    }),
    id: 'content.draft-pages',
    kind: 'number',
    path: '/content/pages?status=draft',
    plugin: 'content',
    title: { en: 'Draft pages', ko: '초안 페이지' },
    unit: { en: 'pages', ko: '건' },
  },
  {
    data: () => {
      const bytes = state.trash.reduce(
        (sum, item) =>
          sum + ('media' in item ? Number(item.media.sizeBytes) : 0),
        0,
      )
      const megabytes = Math.round(bytes / 104_857.6) / 10
      return {
        note: bytes
          ? {
              en: `Includes ${megabytes} MB in the trash`,
              ko: `휴지통 ${megabytes}MB 포함`,
            }
          : null,
        value: 1.2,
      }
    },
    id: 'media.usage',
    kind: 'number',
    path: '/media',
    plugin: 'media',
    title: { en: 'Media storage', ko: '미디어 사용량' },
    unit: { en: 'GB', ko: 'GB' },
  },
  {
    data: null,
    id: 'forms.response-trend',
    kind: 'chart',
    path: '/dashboard/widget?id=forms.response-trend',
    plugin: 'forms',
    title: { en: 'Form response trend', ko: '폼 응답 추이' },
    unit: { en: 'responses', ko: '건' },
  },
  {
    data: null,
    id: 'dashboard.shortcuts',
    kind: 'shortcuts',
    path: null,
    plugin: 'dashboard',
    title: { en: 'Shortcuts', ko: '바로가기' },
    unit: null,
  },
]

const DAY = 86_400_000

/** The same count for the same date, whatever period it is part of. */
function demoDays(search: URLSearchParams) {
  const today = Date.parse(new Date().toLocaleDateString('sv-SE'))
  const to = search.get('to')
  const from = search.get('from')
  const last = to ? Date.parse(to) : today
  const count = from
    ? (last - Date.parse(from)) / DAY + 1
    : Number(search.get('days') ?? 30)
  const day = (time: number) => ({
    count: ((time / DAY) * 7) % 6,
    date: new Date(time).toISOString().slice(0, 10),
  })
  const all = Array.from({ length: count * 2 }, (_, index) =>
    day(last - (count * 2 - 1 - index) * DAY),
  )
  return {
    days: all.slice(count),
    previousTotal: all
      .slice(0, count)
      .reduce((sum, { count }) => sum + count, 0),
  }
}

function handleDashboard(path: string, method: string, url: URL) {
  if (!path.startsWith('/api/dashboard') || method !== 'GET') return null

  const saved = (state.settings['/api/dashboard/settings'] ??
    {}) as DemoArrangement
  const shown = new Map(saved.widgets?.map((item) => [item.id, item.shown]))
  const order = saved.widgets?.map((item) => item.id) ?? []
  const widgets = [...DEMO_WIDGETS]
    .sort((a, b) => order.indexOf(a.id) - order.indexOf(b.id))
    .map(({ data, unit, ...widget }) => ({
      ...widget,
      new: false,
      placed: shown.has(widget.id),
      shown: shown.get(widget.id) ?? widget.kind === 'number',
    }))
  const shortcuts = saved.shortcuts ?? []

  if (path === '/api/dashboard') {
    return json({
      shortcuts: shortcuts.filter((shortcut) => shortcut.shown),
      widgets: widgets.filter(
        (widget) =>
          widget.shown &&
          (widget.kind !== 'shortcuts' ||
            shortcuts.some((shortcut) => shortcut.shown)),
      ),
    })
  }
  if (path === '/api/dashboard/arrangement') return json({ shortcuts, widgets })

  const widget = DEMO_WIDGETS.find(
    ({ id }) => path === `/api/dashboard/widgets/${encodeURIComponent(id)}`,
  )
  if (!widget || widget.kind === 'shortcuts') return null
  if (widget.data)
    return json({
      chart: null,
      number: { ...widget.data(), unit: widget.unit },
      previousTotal: null,
      title: widget.title,
    })
  const { days, previousTotal } = demoDays(url.searchParams)
  return json({
    chart: {
      days,
      subject: { en: 'Form responses', ko: '폼 응답' },
      unit: widget.unit,
    },
    number: null,
    previousTotal,
    title: widget.title,
  })
}

function handleMemos(path: string, method: string, init?: RequestInit) {
  if (path === '/api/example-memo-plugin' && method === 'GET') {
    return json({ memos: state.memos })
  }
  if (path === '/api/example-memo-plugin' && method === 'POST') {
    const memo = {
      ...bodyOf(init),
      createdAt: DEMO_NOW,
      id: sequence + 1,
      updatedAt: DEMO_NOW,
    }
    sequence += 1
    state.memos.unshift(memo)
    return json(memo, 201)
  }
  const match = path.match(/^\/api\/example-memo-plugin\/(\d+)$/)
  if (!match) return null
  const memo = state.memos.find((entry) => entry.id === Number(match[1]))
  if (!memo) return json({ error: 'Memo not found.' }, 404)
  if (method === 'PATCH')
    Object.assign(memo, bodyOf(init), { updatedAt: DEMO_NOW })
  if (method === 'DELETE')
    state.memos = state.memos.filter((item) => item !== memo)
  return json(memo)
}

function handleRedirects(path: string, method: string, init?: RequestInit) {
  if (path === '/api/redirects' && method === 'GET') {
    return json({ redirects: state.redirects })
  }
  if (path === '/api/redirects' && method === 'POST') {
    const redirect = {
      ...bodyOf(init),
      createdAt: DEMO_NOW,
      createdBy: 'demo-admin',
      id: id('redirect'),
      updatedAt: DEMO_NOW,
    }
    state.redirects.unshift(redirect)
    return json(redirect, 201)
  }
  const match = path.match(/^\/api\/redirects\/([^/]+)$/)
  if (!match) return null
  const redirect = state.redirects.find((entry) => entry.id === match[1])
  if (!redirect) return json({ error: 'Redirect not found.' }, 404)
  if (method === 'PUT')
    Object.assign(redirect, bodyOf(init), { updatedAt: DEMO_NOW })
  if (method === 'DELETE') {
    state.redirects = state.redirects.filter((item) => item !== redirect)
  }
  return json(redirect)
}

const FORM_NAME_IN_USE = {
  code: 'FORM_NAME_IN_USE',
  error: 'A form with this name already exists',
}

function handleForms(
  path: string,
  method: string,
  init: RequestInit | undefined,
  url: URL,
) {
  const answer = answerSubmissions(state, path, method, url, () => bodyOf(init))
  if (answer) return json(answer.body, answer.status)
  if (path.startsWith('/api/forms/files/'))
    return new Response('A file of the demo')
  if (path === '/api/forms' && method === 'GET')
    return json({
      forms: state.forms.map((form) => ({
        ...form,
        submissionCount: state.submissions[String(form.id)]?.length ?? 0,
      })),
    })
  const match = path.match(/^\/api\/forms\/([^/]+)$/)
  const form = state.forms.find((entry) => entry.id === match?.[1])
  const taken = (name: unknown) =>
    state.forms.some((entry) => entry !== form && entry.name === name)
  if (path === '/api/forms' && method === 'POST') {
    const created = {
      ...bodyOf(init),
      createdAt: DEMO_NOW,
      createdBy: 'demo-admin',
      edits: {},
      id: id('form'),
      updatedAt: DEMO_NOW,
    }
    if (taken(bodyOf(init).name)) return json(FORM_NAME_IN_USE, 409)
    state.forms.unshift(created)
    return json(created, 201)
  }
  if (!match) return null
  if (!form) return json({ error: 'Form not found.' }, 404)
  if (method === 'PUT') {
    const { base: _base, ...changes } = bodyOf(init)
    if (taken(changes.name)) return json(FORM_NAME_IN_USE, 409)
    Object.assign(form, changes, {
      // Languages that are left out keep their message.
      successMessageTranslations: {
        ...(form.successMessageTranslations as object),
        ...(changes.successMessageTranslations as object | undefined),
      },
      updatedAt: DEMO_NOW,
    })
  }
  if (method === 'DELETE') {
    state.forms = state.forms.filter((item) => item !== form)
    delete state.submissions[match[1]]
  }
  return json(form)
}

function handleMedia(
  path: string,
  method: string,
  init: RequestInit | undefined,
  url: URL,
) {
  // Kept with the settings of the other plugins.
  if (path === '/api/media/settings') return null
  const settings = state.settings['/api/media/settings']
  if (path === '/api/media/rules' && method === 'GET') {
    return json({ altTextRequired: settings.altTextRequired })
  }
  if (path === '/api/media' && method === 'GET') {
    const search = (url.searchParams.get('search') ?? '').toLowerCase()
    const kind = url.searchParams.get('kind')
    const found = state.media.filter(
      ({ mimeType, originalName }) =>
        String(originalName).toLowerCase().includes(search) &&
        (!kind || String(mimeType).startsWith('image/') === (kind === 'image')),
    )
    const page = pageOf(found, url, 24)
    return json({
      maxDocumentMegabytes: settings.maxDocumentMegabytes,
      maxUploadMegabytes: settings.maxUploadMegabytes,
      media: page.items,
      page: page.page,
      pageSize: page.pageSize,
      total: found.length,
      totalBytes: found.reduce((sum, item) => sum + Number(item.sizeBytes), 0),
    })
  }
  if (path === '/api/media' && method === 'POST') {
    const file = init?.body instanceof FormData ? init.body.get('file') : null
    if (!(file instanceof File)) return json({ error: 'No file.' }, 400)
    const mediaId = String(sequence + 1).padStart(32, '0')
    sequence += 1
    const media = {
      altText: '',
      createdAt: new Date().toISOString(),
      id: mediaId,
      // Few computers know the type of this one.
      mimeType: file.type || 'application/vnd.hancom.hwp',
      originalName: file.name,
      reference: `media:${mediaId}`,
      sizeBytes: file.size,
      uploadedBy: 'admin',
      url: URL.createObjectURL(file),
    }
    state.media.unshift(media)
    return json(media)
  }
  const match = path.match(/^\/api\/media\/([^/]+)(\/uses)?$/)
  const found = match && state.media.find((entry) => entry.id === match[1])
  if (!match) return null
  if (!found) return json({ error: 'Media not found.' }, 404)
  if (match[2]) {
    return json({
      uses: state.contentEntries
        .filter((entry) =>
          JSON.stringify([entry.fields, entry.translations]).includes(
            String(found.reference),
          ),
        )
        .map(({ collection, id, title }) => ({ collection, id, title })),
    })
  }
  if (method === 'GET') return json(found)
  if (method === 'PATCH') return json(Object.assign(found, bodyOf(init)))
  if (method !== 'DELETE') return null
  state.media = state.media.filter((entry) => entry !== found)
  state.trash.unshift(discardedMedia(found))
  return json({ deletedId: found.id, success: true })
}

function handleAudit(method: string, url: URL, init?: RequestInit) {
  const names = state.users.map(({ name, username }) => [username, name])
  return answerAudit(
    state.auditEvents,
    { ...Object.fromEntries(names), 'old-editor': null },
    state.settings['/api/audit-log/settings'] as {
      accessYears: number
      changeYears: number
    },
    { body: bodyOf(init), method, url },
  )
}

function handleSearch(path: string, method: string, url: URL) {
  if (path !== '/api/search' || method !== 'GET') return null
  const query = (url.searchParams.get('q') ?? '').toLowerCase()
  const status = url.searchParams.get('status') ?? ''
  const results = state.contentEntries
    .filter((entry) => {
      const haystack =
        `${entry.title} ${entry.slug} ${JSON.stringify(entry.fields)}`.toLowerCase()
      return (
        haystack.includes(query) && (status === '' || entry.status === status)
      )
    })
    .map((entry) => ({
      collection: entry.collection,
      excerpt: entry.fields.excerpt ?? '',
      id: entry.id,
      relevance: 1,
      status: entry.status,
      subject: `${entry.collection}:${entry.id}`,
      title: entry.title,
      updatedAt: entry.updatedAt,
      url: '/content/pages',
    }))
  const page = pageOf(results, url, 20)
  return json({
    page: page.page,
    pageSize: page.pageSize,
    query: url.searchParams.get('q') ?? '',
    results: page.items,
    total: results.length,
  })
}

function handleWebhooks(
  path: string,
  method: string,
  init: RequestInit | undefined,
  url: URL,
) {
  if (path === '/api/webhooks' && method === 'GET') {
    return json({ webhooks: state.webhooks })
  }
  if (path === '/api/webhooks' && method === 'POST') {
    const webhook = {
      ...bodyOf(init),
      createdAt: DEMO_NOW,
      hasSecret: true,
      id: id('webhook'),
      updatedAt: DEMO_NOW,
    }
    state.webhooks.unshift(webhook)
    return json(webhook, 201)
  }
  if (path === '/api/webhooks/deliveries' && method === 'GET') {
    const status = url.searchParams.get('status') ?? ''
    const filtered =
      status === ''
        ? state.deliveries
        : state.deliveries.filter((delivery) => delivery.status === status)
    const page = pageOf(filtered, url, 25)
    return json({
      deliveries: page.items,
      page: page.page,
      pageSize: page.pageSize,
      total: filtered.length,
    })
  }
  const retry = path.match(/^\/api\/webhooks\/deliveries\/([^/]+)\/retry$/)
  if (retry && method === 'POST') {
    const delivery = state.deliveries.find((entry) => entry.id === retry[1])
    if (!delivery) return json({ error: 'Delivery not found.' }, 404)
    Object.assign(delivery, {
      attempts: 0,
      lastError: null,
      responseStatus: null,
      status: 'pending',
      updatedAt: DEMO_NOW,
    })
    return json(delivery)
  }
  const match = path.match(/^\/api\/webhooks\/([^/]+)$/)
  if (!match) return null
  const webhook = state.webhooks.find((entry) => entry.id === match[1])
  if (!webhook) return json({ error: 'Webhook not found.' }, 404)
  if (method === 'PUT')
    Object.assign(webhook, bodyOf(init), {
      hasSecret: true,
      updatedAt: DEMO_NOW,
    })
  if (method === 'DELETE') {
    state.webhooks = state.webhooks.filter((item) => item !== webhook)
    state.deliveries = state.deliveries.filter(
      (item) => item.webhookId !== match[1],
    )
  }
  return json(webhook)
}

function handleContent(
  path: string,
  method: string,
  init: RequestInit | undefined,
  url: URL,
) {
  const named = path.split('/')[4]
  const entry = state.contentEntries.find(({ id }) => id === named)
  const gone = state.trash.find(({ id }) => id === named)
  if (gone && !entry) {
    const { deletedAt, deletedBy } = gone
    return json(
      { code: 'DELETED', deletedAt, deletedBy, restorable: true },
      410,
    )
  }
  const answer = answerContent(
    state.contentEntries,
    path,
    method,
    bodyOf(init),
    url,
    () => id('page'),
  )
  if (entry && method === 'DELETE') state.trash.unshift(discardedEntry(entry))
  return answer && json(answer.body, answer.status)
}

function handleTrash(
  path: string,
  method: string,
  init: RequestInit | undefined,
  url: URL,
) {
  const answer = answerTrash(state, path, method, url, bodyOf(init))
  return answer && json(answer)
}

function handleMenus(path: string, method: string, init?: RequestInit) {
  if (path === '/api/menus/hidden') return json(state.hiddenMenus)
  const plugin = path.match(/^\/api\/plugins\/([^/]+)\/menu$/)?.[1]
  if (!plugin || method !== 'PUT') return null
  state.hiddenMenus = state.hiddenMenus.filter((name) => name !== plugin)
  if (!bodyOf(init).shown) state.hiddenMenus.push(plugin)
  return json(state.hiddenMenus)
}

function handleSettings(path: string, method: string, init?: RequestInit) {
  if (!path.endsWith('/settings')) return null
  if (method === 'GET') return json(state.settings[path] ?? {})
  if (method === 'PATCH') {
    state.settings[path] = withChanges(state.settings[path] ?? {}, bodyOf(init))
    return json(state.settings[path])
  }
  return null
}

function mockResponse(url: URL, method: string, init?: RequestInit): Response {
  const path = url.pathname.replace(DEMO_BASE_PATH, '')
  return (
    handleSecurity(path, method, init) ??
    handleUsers(path, method, init) ??
    handleDashboard(path, method, url) ??
    handleMemos(path, method, init) ??
    handleRedirects(path, method, init) ??
    handleForms(path, method, init, url) ??
    handleMedia(path, method, init, url) ??
    handleAudit(method, url, init) ??
    handleSearch(path, method, url) ??
    handleWebhooks(path, method, init, url) ??
    handleContent(path, method, init, url) ??
    handleTrash(path, method, init, url) ??
    handleMenus(path, method, init) ??
    handleSettings(path, method, init) ??
    json(
      { error: `No demo response is registered for ${method} ${path}.` },
      404,
    )
  )
}

/** The demo has no server that could answer an `<img>`. */
export const demoMediaUrl = (reference: string) =>
  String(state.media.find((item) => item.reference === reference)?.url ?? '')

/** Installs the browser-only API simulator used by the public GitHub Pages demo. */
export function installMockApi(): void {
  if (installed || typeof window === 'undefined') return
  installed = true
  const nativeFetch = window.fetch.bind(window)
  window.fetch = async (input: RequestInfo | URL, init?: RequestInit) => {
    const rawUrl = input instanceof Request ? input.url : String(input)
    const url = new URL(rawUrl, window.location.origin)
    const method = (
      init?.method ?? (input instanceof Request ? input.method : 'GET')
    ).toUpperCase()
    if (
      url.pathname === '/api' ||
      url.pathname.startsWith('/api/') ||
      url.pathname.startsWith(`${DEMO_BASE_PATH}/api/`)
    ) {
      return mockResponse(url, method, init)
    }
    return nativeFetch(input, init)
  }
}

/** Restores the deterministic seed data for another demo session. */
export function resetMockApi(): void {
  sequence = 100
  state = createDemoState()
}
