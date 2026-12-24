import type {
  PluginActivity,
  SettingChange,
  SettingNote,
} from '@/lib/plugin-parts'

const TEXT = {
  en: {
    account: 'Administrator account',
    addresses: { added: 'added', changed: 'note changed', removed: 'deleted' },
    allowed: 'Allowed IP addresses',
    noName: '(no name)',
    recovered: 'Temporary password given out, two-step verification off',
    roles: { admin: 'Super administrator', user: 'Administrator' } as Record<
      string,
      string
    >,
    security: 'Access security',
  },
  ko: {
    account: '관리자 계정',
    addresses: { added: '추가', changed: '메모 수정', removed: '삭제' },
    allowed: '허용 IP',
    noName: '(이름 없음)',
    recovered: '임시 비밀번호 발급, 2단계 인증 끔',
    roles: { admin: '최고 관리자', user: '일반 관리자' } as Record<
      string,
      string
    >,
    security: '접속 보안',
  },
}

const string = (value: unknown) => (typeof value === 'string' ? value : '')
const object = (value: unknown) =>
  (typeof value === 'object' && value !== null ? value : {}) as Record<
    string,
    unknown
  >

/** Settings that differ between `before` and `after`. */
function differences(payload: Record<string, unknown>): SettingChange[] {
  const before = object(payload.before)
  return Object.entries(object(payload.after))
    .map(([key, after]) => ({ after, before: before[key], key }))
    .filter(
      (change) =>
        JSON.stringify(change.before) !== JSON.stringify(change.after),
    )
}

/** Which addresses came and went. */
function addressNotes(
  { after, before }: SettingChange,
  { addresses, allowed }: (typeof TEXT)['ko'],
): SettingNote[] {
  const listed = (setting: unknown) =>
    new Map(
      (Array.isArray(setting) ? setting : []).map((entry) => {
        const { note, range } = object(entry)
        return [string(range), string(note)]
      }),
    )
  const [old, now] = [listed(before), listed(after)]
  const ranges = {
    added: [...now.keys()].filter((range) => !old.has(range)),
    // Only what people wrote next to it.
    changed: [...now.keys()].filter(
      (range) => old.has(range) && old.get(range) !== now.get(range),
    ),
    removed: [...old.keys()].filter((range) => !now.has(range)),
  }
  return (['added', 'removed', 'changed'] as const).flatMap((what) =>
    ranges[what].length > 0
      ? [
          {
            label: `${allowed} ${addresses[what]}`,
            value: ranges[what].join(', '),
          },
        ]
      : [],
  )
}

export const activity: PluginActivity = {
  describe: ({ name, payload }, { configured, locale, on, person }) => {
    const text = TEXT[locale]
    const account = (notes: string[] = []) =>
      on(text.account, person(payload.username), notes)
    const role = (value: unknown) => text.roles[string(value)] ?? string(value)

    switch (name) {
      case 'auth.address_limit.turned_off':
        return configured(text.security, '', [
          { after: false, before: true, key: 'limitAddresses' },
        ])
      case 'auth.admin.recovered':
        return account([text.recovered])
      case 'auth.security.changed':
        return configured(text.security, '', differences(payload))
      case 'auth.user.created':
        return account([role(payload.role)])
      case 'auth.user.renamed':
        return account([
          `${string(payload.from) || text.noName} → ${string(payload.to)}`,
        ])
      case 'auth.user.role_changed':
        return account([`${role(payload.from)} → ${role(payload.to)}`])
      default:
        return account()
    }
  },
  settings: (locale) => {
    const text = TEXT[locale]
    const notes = (change: SettingChange) => addressNotes(change, text)
    return locale === 'ko'
      ? {
          allowedAddresses: { label: text.allowed, notes },
          idleMinutes: { label: '자동 로그아웃', unit: '분' },
          limitAddresses: {
            label: text.allowed,
            switch: { off: '사용 안 함', on: '사용' },
          },
          lockMinutes: { label: '잠금 시간', unit: '분' },
          maxFailures: { label: '로그인 실패 잠금', unit: '회' },
          requireOtp: { label: '2단계 인증 필수' },
        }
      : {
          allowedAddresses: { label: text.allowed, notes },
          idleMinutes: { label: 'Automatic sign-out', unit: ' min' },
          limitAddresses: {
            label: text.allowed,
            switch: { off: 'Not used', on: 'Used' },
          },
          lockMinutes: { label: 'Length of the lock', unit: ' min' },
          maxFailures: { label: 'Lock after failures' },
          requireOtp: { label: 'Two-step verification for everyone' },
        }
  },
}
