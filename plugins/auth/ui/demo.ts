import { DAY, DEMO_ADDRESS, DEMO_NOW, json } from '@/lib/demo'
import type { DemoRecord, PluginDemo } from '@/lib/plugin-parts'
import { withChanges } from '@/lib/settings'

import { rangeKey } from './address-range'
import type { Administrator, Role } from './administrators-api'
import type { SecuritySettings } from './security-api'

const RECOVERY_CODES = [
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
const PASSWORD = 'k7dm-2xqe-9rtb-hw4n'
const TOKENS = {
  access_token: 'yeollin-demo-access-token',
  expires_in: 3600,
  refresh_token: 'yeollin-demo-refresh-token',
}

const inSevenDays = () => new Date(Date.now() + 7 * DAY).toISOString()

/** Someone who never signed in still has a temporary password. */
const administrator = (
  id: number,
  username: string,
  name: string,
  role: Role,
  lastSignInAt: string | null = null,
  otpEnabled = false,
): Administrator => ({
  id,
  lastSignInAt,
  name,
  otpEnabled,
  role,
  temporaryPasswordUntil: lastSignInAt ? null : inSevenDays(),
  username,
})

export const demo: PluginDemo = (server) => {
  let users = [
    administrator(1, 'admin', '김하늘', 'admin', DEMO_NOW),
    administrator(2, 'editor', '이도윤', 'admin', '2026-09-01T00:12:00Z', true),
    administrator(3, 'seojun', '박서준', 'user', '2026-08-31T08:03:00Z'),
    administrator(4, 'parkjy', '박지영', 'user'),
  ]
  const [me] = users
  /** Usernames of deleted accounts. */
  const retired: string[] = []
  let otpEnabledAt: string | null = null
  let security: SecuritySettings = {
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
  }

  const answerSecurity = (method: string, body: Record<string, unknown>) => {
    if (method === 'PATCH') {
      const settings = withChanges(
        security,
        body.settings as Record<string, unknown>,
      )
      if (settings.limitAddresses && settings.allowedAddresses.length === 0) {
        return json({ code: 'NO_ALLOWED_ADDRESS' }, 400)
      }
      const allowed = settings.allowedAddresses.some(({ range }) =>
        rangeKey(DEMO_ADDRESS)?.startsWith(rangeKey(range) ?? '-'),
      )
      if (settings.limitAddresses && !allowed && !body.lockMeOut) {
        return json({ code: 'OWN_ADDRESS_NOT_ALLOWED' }, 409)
      }
      security = settings
    }
    return json({
      accountsWithoutOtp: users.filter(({ otpEnabled }) => !otpEnabled).length,
      settings: security,
      yourAddress: DEMO_ADDRESS,
    })
  }

  const setOtp = (at: string | null) => {
    otpEnabledAt = at
    me.otpEnabled = Boolean(at)
  }

  const answerMe = (method: string, body: Record<string, unknown>) => {
    const { role, username } = me
    if (method === 'PATCH') {
      if (typeof body.name === 'string') me.name = body.name
      return json({ ...body, name: me.name, otpEnabledAt, role, username })
    }
    return json({
      locale: null,
      name: me.name,
      otpEnabledAt,
      otpRequired: security.requireOtp,
      role,
      username,
    })
  }

  const create = (body: Record<string, unknown>) => {
    const { name, role, username: typed } = body as unknown as Administrator
    const username = typed.trim().toLowerCase()
    if (users.some((entry) => entry.username === username)) {
      return json({ code: 'USERNAME_TAKEN' }, 409)
    }
    if (retired.includes(username)) {
      return json({ code: 'USERNAME_RETIRED' }, 409)
    }
    const user = administrator(server.next(), username, name ?? '', role)
    users.push(user)
    return json({ temporaryPassword: PASSWORD, user })
  }

  return {
    answer: ({ body, method, path }) => {
      if (path === '/api/auth/security') return answerSecurity(method, body)
      if (path === '/api/auth/me') return answerMe(method, body)
      if (path === '/api/auth/users') {
        return method === 'POST'
          ? create(body)
          : json({ total: users.length, users })
      }
      if (path === '/api/auth/setup' && method === 'GET') {
        return json({ required: false })
      }
      if (path === '/api/auth/login' || path === '/api/auth/password') {
        return json(TOKENS)
      }
      if (path === '/api/auth/otp/start') {
        return json({ enrollment: 'demo', secret: 'JBSWY3DPEHPK3PXP' })
      }
      if (path === '/api/auth/otp' && method === 'POST') {
        setOtp(new Date().toISOString())
        return json({ recoveryCodes: RECOVERY_CODES })
      }
      if (path === '/api/auth/otp/disable') {
        setOtp(null)
        return json({ role: me.role, username: me.username })
      }
      const named = path.match(/^\/api\/auth\/names\/([^/]+)$/)?.[1]
      if (named) {
        const known = users.find(({ username }) => username === named)
        return json({ name: known?.name ?? null })
      }
      const [, id, action] =
        path.match(/^\/api\/auth\/users\/(\d+)(\/password|\/otp)?$/) ?? []
      if (!id) return null
      const user = users.find((entry) => entry.id === Number(id))
      if (!user) return json({ error: 'User not found.' }, 404)
      if (action === '/password') {
        user.temporaryPasswordUntil = inSevenDays()
        return json({ temporaryPassword: PASSWORD, user })
      }
      if (action === '/otp') user.otpEnabled = false
      else if (method === 'PATCH') Object.assign(user, body)
      else if (method === 'DELETE') {
        users = users.filter((item) => item !== user)
        retired.push(user.username)
      }
      return json(user)
    },
    people: () => ({
      ...Object.fromEntries(
        users.map(({ name, username }) => [username, name]),
      ),
      'old-editor': null,
    }),
    records: records(),
  }
}

function records(): DemoRecord[] {
  const elsewhere = '198.18.0.77'
  const NAMES = {
    addressRefused: 'auth.address_refused',
    locked: 'auth.sign_in_locked',
    secondStepFailed: 'auth.second_step_failed',
    signedIn: 'auth.signed_in',
    signedOut: 'auth.signed_out',
    signInFailed: 'auth.sign_in_failed',
  }
  const visit = (
    hours: number,
    action: keyof typeof NAMES,
    actor: string | null,
    browser = 'Chrome · Windows',
    address = DEMO_ADDRESS,
  ): DemoRecord => ({
    action,
    actor,
    address,
    hours,
    kind: 'access',
    name: NAMES[action],
    payload: { browser, username: actor },
  })
  const change = (
    hours: number,
    name: string,
    action: string,
    actor: string | null,
    payload: Record<string, unknown>,
    address?: null,
  ): DemoRecord => ({
    action,
    actor,
    address,
    hours,
    kind: 'change',
    name: `auth.${name}`,
    payload,
  })
  const people = ['admin', 'editor', 'seojun']

  return [
    visit(0.1, 'signedIn', 'admin'),
    change(1, 'user.role_changed', 'roleChanged', 'admin', {
      from: 'admin',
      to: 'user',
      username: 'seojun',
    }),
    change(1.4, 'user.created', 'accountCreated', 'admin', {
      role: 'user',
      username: 'parkjy',
    }),
    visit(5.2, 'signedIn', 'editor', 'Edge · Windows', '203.0.113.31'),
    visit(15, 'locked', 'editor', 'Chrome · macOS', elsewhere),
    visit(15.1, 'signInFailed', 'editor', 'Chrome · macOS', elsewhere),
    visit(15.2, 'signInFailed', null, 'Chrome · macOS', elsewhere),
    change(18, 'security.changed', 'settingsChanged', 'admin', {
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
    change(
      20,
      'admin.recovered',
      'recovered',
      null,
      { username: 'admin' },
      null,
    ),
    visit(22.4, 'signedIn', 'seojun', 'Whale · Windows'),
    visit(29, 'addressRefused', 'admin', 'Chrome · Android', '192.0.2.200'),
    visit(30, 'secondStepFailed', 'editor', 'Safari · iOS', '203.0.113.31'),
    change(31, 'otp.reset', 'otpReset', 'admin', { username: 'editor' }),
    change(33, 'user.renamed', 'renamed', 'seojun', {
      from: '박서쥰',
      to: '박서준',
      username: 'seojun',
    }),
    visit(36, 'signedOut', 'admin'),
    ...Array.from({ length: 28 }, (_, index) =>
      visit(40 + index * 4, 'signedIn', people[index % people.length]),
    ),
    // From before the address was kept.
    change(
      24 * 30,
      'password.reset',
      'passwordReset',
      'admin',
      { username: 'old-editor' },
      null,
    ),
  ]
}
