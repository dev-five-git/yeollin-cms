import {
  AUDIT_ACTIONS,
  type AuditAction,
  type AuditRecord,
  type People,
  RECORD_KINDS,
  type RecordKind,
} from './audit-log'

type Row = AuditRecord & { kind: RecordKind }

const OFFICE = '203.0.113.24'

/** Records of the last weeks, newest first. */
export function demoRecords(): Row[] {
  let id = 4000
  const row = (
    hours: number,
    kind: RecordKind,
    name: string,
    action: AuditAction,
    actor: string | null,
    payload: Record<string, unknown>,
    address: string | null = OFFICE,
  ): Row => ({
    action,
    actor,
    address,
    createdAt: new Date(Date.now() - hours * 3_600_000).toISOString(),
    id: id--,
    kind,
    name,
    payload,
  })
  const visit = (
    hours: number,
    action: AuditAction,
    actor: string | null,
    browser = 'Chrome · Windows',
    address = OFFICE,
  ) => {
    const names: Partial<Record<AuditAction, string>> = {
      addressRefused: 'auth.address_refused',
      locked: 'auth.sign_in_locked',
      secondStepFailed: 'auth.second_step_failed',
      signedIn: 'auth.signed_in',
      signedOut: 'auth.signed_out',
      signInFailed: 'auth.sign_in_failed',
    }
    const payload = { browser, username: actor }
    return row(
      hours,
      'access',
      names[action] ?? '',
      action,
      actor,
      payload,
      address,
    )
  }
  const elsewhere = '198.18.0.77'
  const opened = (hours: number, actor: string, number: number) =>
    row(hours, 'personal', 'forms.submission-viewed', 'viewed', actor, {
      formName: '행사 참가 신청',
      number,
    })
  const people = ['admin', 'editor', 'seojun']

  return [
    visit(0.1, 'signedIn', 'admin'),
    row(0.4, 'personal', 'forms.submissions-exported', 'downloaded', 'admin', {
      count: 86,
      formName: '행사 참가 신청',
      from: '2026-09-27',
      numbers: '912-980, 998, 1003-1018',
      reason: 'work',
      reasonDetail: '11월 축제 참가자 명단 확인',
      searched: true,
      to: '2026-10-26',
    }),
    opened(0.6, 'admin', 1024),
    row(1, 'change', 'auth.user.role_changed', 'roleChanged', 'admin', {
      from: 'admin',
      to: 'user',
      username: 'seojun',
    }),
    row(1.4, 'change', 'auth.user.created', 'accountCreated', 'admin', {
      role: 'user',
      username: 'parkjy',
    }),
    row(2, 'personal', 'forms.file-downloaded', 'downloaded', 'editor', {
      formName: '행사 참가 신청',
      number: 1024,
    }),
    row(4, 'change', 'content.published', 'published', 'editor', {
      content: { collection: 'pages', title: '기관 소개' },
    }),
    row(5, 'change', 'settings.changed', 'settingsChanged', 'admin', {
      changes: [{ after: 30, before: 20, key: 'maxDocumentMegabytes' }],
      plugin: 'media',
    }),
    visit(5.2, 'signedIn', 'editor', 'Edge · Windows', '203.0.113.31'),
    row(6, 'change', 'webhooks.updated', 'edited', 'admin', {
      changes: [
        {
          after: 'hooks.example.com/…c3d4',
          before: 'hooks.example.com/…a1b2',
          key: 'url',
        },
        {
          after: ['forms.submitted', 'content.published'],
          before: ['forms.submitted'],
          key: 'eventNames',
        },
        { after: null, before: null, key: 'secret' },
      ],
      name: '알림 메신저',
    }),
    row(7, 'change', 'webhooks.updated', 'edited', 'editor', {
      changes: [{ after: false, before: true, key: 'enabled' }],
      name: '알림 메신저',
    }),
    visit(15, 'locked', 'editor', 'Chrome · macOS', elsewhere),
    visit(15.1, 'signInFailed', 'editor', 'Chrome · macOS', elsewhere),
    visit(15.2, 'signInFailed', null, 'Chrome · macOS', elsewhere),
    row(18, 'change', 'auth.security.changed', 'settingsChanged', 'admin', {
      after: {
        allowedAddresses: [
          { note: '서울 본사', range: '203.0.113.0/24' },
          { note: '지사', range: '198.51.100.17' },
        ],
        limitAddresses: true,
        maxFailures: 3,
      },
      before: {
        allowedAddresses: [
          { note: '본사', range: '203.0.113.0/24' },
          { note: '옛 사무실', range: '192.0.2.45' },
        ],
        limitAddresses: false,
        maxFailures: 5,
      },
    }),
    row(19, 'change', 'settings.changed', 'settingsChanged', 'admin', {
      changes: [{ after: false, before: true, key: 'altTextRequired' }],
      plugin: 'media',
    }),
    row(
      20,
      'change',
      'auth.admin.recovered',
      'recovered',
      null,
      {
        username: 'admin',
      },
      null,
    ),
    row(22, 'change', 'media.uploaded', 'uploaded', 'seojun', {
      media: { originalName: '본관 전경.jpg' },
    }),
    visit(22.4, 'signedIn', 'seojun', 'Whale · Windows'),
    row(23, 'change', 'content.deleted', 'deleted', 'admin', {
      content: { collection: 'pages', title: '2025 행사 안내' },
    }),
    row(24, 'personal', 'forms.submission-deleted', 'deleted', 'seojun', {
      formName: '행사 참가 신청',
      number: 998,
    }),
    visit(29, 'addressRefused', 'admin', 'Chrome · Android', '192.0.2.200'),
    visit(30, 'secondStepFailed', 'editor', 'Safari · iOS', '203.0.113.31'),
    row(31, 'change', 'auth.otp.reset', 'otpReset', 'admin', {
      username: 'editor',
    }),
    row(33, 'change', 'auth.user.renamed', 'renamed', 'seojun', {
      from: '박서쥰',
      to: '박서준',
      username: 'seojun',
    }),
    row(35, 'change', 'content.translation_saved', 'edited', 'editor', {
      collection: 'pages',
      locale: 'en',
      title: '기관 소개',
    }),
    visit(36, 'signedOut', 'admin'),
    ...Array.from({ length: 28 }, (_, index) =>
      visit(40 + index * 4, 'signedIn', people[index % people.length]),
    ),
    ...Array.from({ length: 24 }, (_, index) =>
      opened(41 + index * 5, people[index % people.length], 1019 - index),
    ),
    // From before the address was kept.
    row(
      24 * 30,
      'change',
      'auth.password.reset',
      'passwordReset',
      'admin',
      {
        username: 'old-editor',
      },
      null,
    ),
  ]
}

const json = (value: unknown, status = 200) =>
  new Response(JSON.stringify(value), {
    headers: { 'Content-Type': 'application/json' },
    status,
  })

/** Answers like the server does. `null` for other addresses. */
export function answerAudit(
  rows: Row[],
  people: People,
  settings: { accessYears: number; changeYears: number },
  {
    body,
    method,
    url,
  }: { body: Record<string, unknown>; method: string; url: URL },
): Response | null {
  const path = url.pathname.slice(url.pathname.indexOf('/api/audit-log'))
  const conditions: Record<string, unknown> =
    method === 'POST' ? body : Object.fromEntries(url.searchParams)
  const text = (name: string) => String(conditions[name] ?? '')
  const kind = RECORD_KINDS.find((known) => known === conditions.kind)
  const day = (value: string) =>
    new Intl.DateTimeFormat('sv-SE', {
      dateStyle: 'short',
      timeZone: 'Asia/Seoul',
    }).format(new Date(value))
  const matches = (row: Row) =>
    (!kind || row.kind === kind) &&
    (!text('actor') || row.actor === text('actor')) &&
    (!text('action') || row.action === text('action')) &&
    (!text('from') || day(row.createdAt) >= text('from')) &&
    (!text('to') || day(row.createdAt) <= text('to')) &&
    [JSON.stringify(row.payload), people[String(row.payload.username)] ?? '']
      .join(' ')
      .toLowerCase()
      .includes(text('search').toLowerCase())

  if (path === '/api/audit-log' && method === 'GET') {
    const found = rows.filter(matches)
    const page = Math.max(1, Number(conditions.page) || 1)
    const pageSize = Number(conditions.pageSize) || 20
    return json({
      ...settings,
      events: found.slice((page - 1) * pageSize, page * pageSize),
      page,
      pageSize,
      people,
      total: found.length,
    })
  }
  if (path === '/api/audit-log/expiring') {
    return json({
      records: Number(conditions.accessYears) < settings.accessYears ? 1240 : 0,
    })
  }
  if (path !== '/api/audit-log/export' || method !== 'POST' || !kind)
    return null
  const events = rows.filter(matches)
  rows.unshift({
    action: AUDIT_ACTIONS.personal[1],
    actor: 'admin',
    address: OFFICE,
    createdAt: new Date().toISOString(),
    id: Date.now(),
    kind: 'personal',
    name: 'audit-log.exported',
    payload: {
      count: events.length,
      from: conditions.from,
      kind,
      reason: conditions.reason,
      reasonDetail: conditions.reasonDetail,
      searched: Boolean(text('search')),
      to: conditions.to,
    },
  })
  return json({ events, people })
}
