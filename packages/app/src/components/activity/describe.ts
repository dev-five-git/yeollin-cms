import { inboxText } from '@/components/forms/inbox-text'
import type { AuditRecord, People } from '@/lib/audit-log'
import { nativeName } from '@/lib/content-edit'
import type { ExportReason } from '@/lib/forms'
import type { Locale } from '@/lib/locale'

import { activityText } from './activity-text'

const TEXT = {
  en: {
    accessSecurity: 'Access security',
    account: 'Administrator account',
    addresses: { added: 'added', changed: 'note changed', removed: 'deleted' },
    another: 'changed',
    altText: 'Alternative text',
    altTexts: { off: 'Recommended', on: 'Required' },
    attachment: 'attached file',
    collections: { pages: 'Page' } as Record<string, string>,
    count: (count: number) => `${count.toLocaleString()} records`,
    form: 'Form',
    formState: { off: 'Closed', on: 'Open' },
    media: 'Media',
    noName: '(no name)',
    notUsed: 'Not used',
    off: 'off',
    oldSlugs: { added: 'Old address added', removed: 'Old address removed' },
    on: 'on',
    pluginSettings: (name: string) => `${name} settings`,
    plugins: {
      'audit-log': 'Activity log',
      content: 'Pages',
      dashboard: 'Dashboard',
      'example-memo-plugin': 'Memo',
      'example-plugin': 'Example',
      forms: 'Forms',
      media: 'Media',
      redirects: 'Redirects',
      search: 'Content search',
      site: 'Site',
      webhooks: 'Webhooks',
    } as Record<string, string>,
    recovered: 'Temporary password given out, two-step verification off',
    redirect: 'Redirect',
    response: 'Response',
    roles: { admin: 'Super administrator', user: 'Administrator' } as Record<
      string,
      string
    >,
    settings: {
      accessYears: 'Visits and personal data',
      allowedAddresses: 'Allowed IP addresses',
      allowPrivateNetworks: 'Internal addresses',
      altTextRequired: 'Alternative text',
      changeYears: 'Settings and accounts',
      defaultLocale: 'Default language',
      enabled: 'Use',
      eventNames: 'Events',
      idleMinutes: 'Automatic sign-out',
      languages: 'Languages',
      limitAddresses: 'Allowed IP addresses',
      lockMinutes: 'Length of the lock',
      maxDocumentMegabytes: 'Largest document',
      maxFailures: 'Lock after failures',
      maxUploadMegabytes: 'Largest image',
      menu: 'Show in the menu',
      name: 'Name',
      requireOtp: 'Two-step verification for everyone',
      secret: 'Signing secret',
      shortcuts: 'Shortcuts',
      siteName: 'Site name',
      timeoutSeconds: 'Time limit',
      timeZone: 'Time zone',
      url: 'Address',
      widgets: 'Widgets',
    } as Record<string, string>,
    translation: (language: string) => `${language} translation`,
    used: 'Used',
    webhook: 'Webhook',
    webhookEvents: {
      'content.deleted': 'Content deleted',
      'content.published': 'Content published',
      'content.unpublished': 'Content unpublished',
      'content.updated': 'Content changed',
      'forms.submitted': 'Form sent',
      'media.deleted': 'Media deleted',
      'media.uploaded': 'Media uploaded',
    } as Record<string, string>,
    units: { Megabytes: 'MB', Minutes: ' min', Seconds: ' s', Years: ' y' },
  },
  ko: {
    accessSecurity: '접속 보안',
    account: '관리자 계정',
    addresses: { added: '추가', changed: '메모 수정', removed: '삭제' },
    another: '바꿈',
    altText: '대체 텍스트',
    altTexts: { off: '권장', on: '필수' },
    attachment: '첨부 파일',
    collections: { pages: '페이지' } as Record<string, string>,
    count: (count: number) => `${count.toLocaleString()}건`,
    form: '폼',
    formState: { off: '닫힘', on: '받는 중' },
    media: '미디어',
    noName: '(이름 없음)',
    notUsed: '사용 안 함',
    off: '끔',
    oldSlugs: { added: '옛 주소 추가', removed: '옛 주소 삭제' },
    on: '켬',
    pluginSettings: (name: string) => `${name} 설정`,
    plugins: {
      'audit-log': '활동 기록',
      content: '페이지',
      dashboard: '대시보드',
      'example-memo-plugin': '메모',
      'example-plugin': '예제',
      forms: '폼',
      media: '미디어',
      redirects: '리다이렉트',
      search: '콘텐츠 검색',
      site: '사이트',
      trash: '휴지통',
      webhooks: '웹훅',
    } as Record<string, string>,
    recovered: '임시 비밀번호 발급, 2단계 인증 끔',
    redirect: '리다이렉트',
    response: '폼 응답',
    roles: { admin: '최고 관리자', user: '일반 관리자' } as Record<
      string,
      string
    >,
    settings: {
      accessYears: '접속 기록, 개인정보 처리 기록',
      allowedAddresses: '허용 IP',
      allowPrivateNetworks: '내부망 주소 허용',
      altTextRequired: '대체 텍스트',
      changeYears: '설정·계정 변경 기록',
      defaultLocale: '기본 언어',
      enabled: '사용 여부',
      eventNames: '보낼 이벤트',
      idleMinutes: '자동 로그아웃',
      languages: '언어',
      limitAddresses: '허용 IP',
      lockMinutes: '잠금 시간',
      maxDocumentMegabytes: '문서 최대 크기',
      maxFailures: '로그인 실패 잠금',
      maxUploadMegabytes: '이미지 최대 크기',
      menu: '메뉴 표시',
      name: '이름',
      requireOtp: '2단계 인증 필수',
      secret: '서명 비밀값',
      shortcuts: '바로가기',
      siteName: '사이트 이름',
      timeoutSeconds: '제한 시간',
      timeZone: '시간대',
      url: '받는 주소',
      widgets: '위젯',
    } as Record<string, string>,
    translation: (language: string) => `${language} 번역`,
    used: '사용',
    webhook: '웹훅',
    webhookEvents: {
      'content.deleted': '콘텐츠 삭제',
      'content.published': '콘텐츠 게시',
      'content.unpublished': '콘텐츠 게시 내림',
      'content.updated': '콘텐츠 수정',
      'forms.submitted': '폼 제출',
      'media.deleted': '미디어 삭제',
      'media.uploaded': '미디어 올림',
    } as Record<string, string>,
    units: {
      Failures: '회',
      Megabytes: 'MB',
      Minutes: '분',
      Seconds: '초',
      Years: '년',
    },
  },
}

const string = (value: unknown) => (typeof value === 'string' ? value : '')
const strings = (value: unknown) =>
  Array.isArray(value) ? value.map(String) : []
const object = (value: unknown) =>
  (typeof value === 'object' && value !== null ? value : {}) as Record<
    string,
    unknown
  >

export interface Described {
  /** What someone looked for, for files. */
  conditions?: string
  /** Numbers of the responses in a file. */
  numbers?: { count: number; list: string }
  /** What changed, or why. One line each where there is room. */
  notes: string[]
  /** The same in one line, or empty if there is nothing to tell. */
  short: string
  /** What it was done to, without how many there were. */
  subject: string
  /** The same in the list. */
  target: string
}

/** Someone with name and username, such as 김하늘 (kimsky). */
export const personWith = (username: string, people: People) =>
  people[username] ? `${people[username]} (${username})` : username

/** Who did it, for one line. */
export function whoDid(
  { actor, name }: AuditRecord,
  people: People,
  locale: Locale,
) {
  if (actor) return personWith(actor, people)
  const text = activityText(locale)
  return isVisit(name) ? text.unknown : text.server
}

const VISITS = new Set([
  'auth.address_refused',
  'auth.second_step_failed',
  'auth.sign_in_failed',
  'auth.sign_in_locked',
  'auth.signed_in',
  'auth.signed_out',
])
const isVisit = (name: string) => VISITS.has(name)

/** Browser and system of a visit, if the request told. */
export const browserOf = ({ payload }: AuditRecord, locale: Locale) =>
  string(payload.browser) || activityText(locale).unknownBrowser

/** An event in words. */
export function describe(
  record: AuditRecord,
  people: People,
  locale: Locale,
): Described {
  const { name, payload } = record
  const text = TEXT[locale]
  const on = (
    kind: string,
    title: string,
    notes: string[] = [],
    short = notes.join(', '),
  ): Described => {
    const target = [kind, title].filter(Boolean).join(' · ')
    return { notes, short, subject: target, target }
  }
  /** Settings of something. Only one of them fits into the list as a whole. */
  const configured = (kind: string, title: string, changes: Change[]) => {
    const notes = changes.flatMap((change) => settingNotes(change, locale))
    const [only] = notes
    const names = changes.map(({ key }) => text.settings[key] ?? key)
    return on(
      kind,
      title,
      notes.map(({ label, value }) => (value ? `${label}: ${value}` : label)),
      notes.length === 1
        ? // Whether it is used needs no name.
          [changes[0].key === 'enabled' ? '' : only.label, only.value]
            .filter(Boolean)
            .join(' ')
        : [...new Set(names)].join(', '),
    )
  }
  const account = (notes: string[] = []) =>
    on(text.account, personWith(string(payload.username), people), notes)
  const role = (value: unknown) => text.roles[string(value)] ?? string(value)

  switch (name) {
    case 'audit-log.exported': {
      const kind = activityText(locale).kinds[payload.kind as 'access']
      return file(on(activityText(locale).title, kind), record, locale)
    }
    case 'auth.address_limit.turned_off':
      return configured(text.accessSecurity, '', [
        { after: false, before: true, key: 'limitAddresses' },
      ])
    case 'auth.admin.recovered':
      return account([text.recovered])
    case 'auth.security.changed':
      return configured(text.accessSecurity, '', differences(payload))
    case 'auth.user.created':
      return account([role(payload.role)])
    case 'auth.user.renamed':
      return account([
        `${string(payload.from) || text.noName} → ${string(payload.to)}`,
      ])
    case 'auth.user.role_changed':
      return account([`${role(payload.from)} → ${role(payload.to)}`])
    case 'forms.file-downloaded':
      return on(text.response, `${numbered(payload)} · ${text.attachment}`)
    case 'forms.submission-deleted':
    case 'forms.submission-viewed':
      return on(text.response, numbered(payload))
    case 'forms.submissions-exported':
      return file(on(text.response, string(payload.formName)), record, locale)
    case 'forms.changed':
      return on(text.form, string(payload.name), [
        payload.enabled ? text.formState.on : text.formState.off,
      ])
    case 'forms.deleted':
      return on(text.form, string(payload.name))
    case 'media.deleted':
      return on(text.media, string(payload.originalName))
    case 'media.updated':
      return on(text.media, string(object(payload.media).originalName), [
        text.altText,
      ])
    case 'media.restored':
    case 'media.uploaded':
      return on(text.media, string(object(payload.media).originalName))
    case 'trash.purged': {
      const kind = string(payload.kind)
      const collection = kind.replace(/^content\./, '')
      return on(
        kind === 'media'
          ? text.media
          : (text.collections[collection] ?? collection),
        string(payload.name),
      )
    }
    case 'redirects.changed':
      return on(
        text.redirect,
        string(payload.sourcePath),
        // An arrow would read as if this was changed to that.
        [string(payload.destinationPath)],
      )
    case 'redirects.deleted':
      return on(text.redirect, string(payload.sourcePath))
    case 'settings.changed': {
      const plugin = string(payload.plugin)
      return configured(
        text.pluginSettings(text.plugins[plugin] ?? plugin),
        '',
        changesOf(payload).map((change) =>
          // As its screen says, where a webhook has only a name.
          plugin === 'site' && change.key === 'name'
            ? { ...change, key: 'siteName' }
            : change,
        ),
      )
    }
    case 'webhooks.created':
    case 'webhooks.deleted': {
      const webhook = object(payload.webhook)
      const all = ['url', 'eventNames'].map((key) => ({
        after: webhook[key],
        before: undefined,
        key,
      }))
      const [{ label, value }] = settingNotes(all[0], locale)
      const { notes } = configured('', '', all)
      return on(
        text.webhook,
        string(webhook.name),
        notes,
        name === 'webhooks.created' ? `${label} ${value}` : '',
      )
    }
    case 'webhooks.updated':
      return configured(text.webhook, string(payload.name), changesOf(payload))
  }
  if (name.startsWith('auth.')) return account()
  if (name.startsWith('content.')) return content(payload, on, locale)
  return on(name, '')
}

const numbered = ({ formName, number }: Record<string, unknown>) =>
  `${string(formName)} #${number}`

function content(
  payload: Record<string, unknown>,
  on: (kind: string, title: string, notes?: string[]) => Described,
  locale: Locale,
) {
  const text = TEXT[locale]
  const entry = { ...payload, ...object(payload.content) }
  const collection = string(entry.collection)
  const { added, removed } = text.oldSlugs
  const lists = [
    [added, strings(entry.added)] as const,
    [removed, strings(entry.removed)] as const,
  ]
  return on(text.collections[collection] ?? collection, string(entry.title), [
    ...(string(payload.locale)
      ? [text.translation(nativeName(string(payload.locale)))]
      : []),
    ...lists.flatMap(([label, slugs]) =>
      slugs.length > 0 ? [`${label} ${slugs.join(', ')}`] : [],
    ),
  ])
}

/** Adds why someone made a file, and of what. */
function file(
  described: Described,
  { payload }: AuditRecord,
  locale: Locale,
): Described {
  const { reasons } = inboxText(locale).export
  const text = activityText(locale)
  const count = Number(payload.count ?? 0)
  const period = [string(payload.from), string(payload.to)].filter(Boolean)
  const numbers = string(payload.numbers)
  const why = [
    reasons[payload.reason as ExportReason],
    string(payload.reasonDetail),
  ]
    .filter(Boolean)
    .join(' · ')
  return {
    ...described,
    conditions: [
      period.length > 0 ? period.join(' ~ ') : text.allTime,
      ...(payload.searched ? [text.searched] : []),
    ].join(' · '),
    notes: [why],
    short: why,
    numbers: numbers
      ? { count, list: numbers.replace(/(\d+)/g, '#$1').replaceAll('-', '~') }
      : undefined,
    target: `${described.target} ${TEXT[locale].count(count)}`,
  }
}

const changesOf = ({ changes }: Record<string, unknown>) =>
  (Array.isArray(changes) ? changes : []) as Change[]

interface Change {
  after: unknown
  before: unknown
  key: string
}

/** Settings that differ between `before` and `after`. */
function differences(payload: Record<string, unknown>): Change[] {
  const before = object(payload.before)
  return Object.entries(object(payload.after))
    .map(([key, after]) => ({ after, before: before[key], key }))
    .filter(
      (change) =>
        JSON.stringify(change.before) !== JSON.stringify(change.after),
    )
}

interface Note {
  label: string
  value: string
}

/** Old and new value of a setting, or which addresses came and went. */
function settingNotes(change: Change, locale: Locale): Note[] {
  return change.key === 'allowedAddresses'
    ? addressNotes(change, locale)
    : [settingNote(change, locale)]
}

function addressNotes({ after, before, key }: Change, locale: Locale): Note[] {
  const text = TEXT[locale]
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
            label: `${text.settings[key]} ${text.addresses[what]}`,
            value: ranges[what].join(', '),
          },
        ]
      : [],
  )
}

/** Old and new value of a setting, unless it has none that fits into a line. */
function settingNote({ after, before, key }: Change, locale: Locale): Note {
  const text = TEXT[locale]
  const label = text.settings[key] ?? key
  // Nobody may read these, so they only tell that there is another one.
  if (before === null && after === null) return { label, value: text.another }
  const unit = Object.entries(text.units).find(([end]) => key.endsWith(end))
  const words = (setting: unknown) => {
    if (typeof setting === 'boolean') {
      if (key === 'altTextRequired') {
        return setting ? text.altTexts.on : text.altTexts.off
      }
      if (['enabled', 'limitAddresses', 'menu'].includes(key)) {
        return setting ? text.used : text.notUsed
      }
      return setting ? text.on : text.off
    }
    if (typeof setting === 'number') return `${setting}${unit?.[1] ?? ''}`
    if (typeof setting === 'string') return setting || '-'
    if (key === 'eventNames') {
      const names = strings(setting)
      return names.map((name) => text.webhookEvents[name] ?? name).join(', ')
    }
    return ''
  }
  const [old, now] = [words(before), words(after)]
  if (!old || !now || old === now) {
    return { label, value: before === undefined ? now : '' }
  }
  return { label, value: `${old} → ${now}` }
}
