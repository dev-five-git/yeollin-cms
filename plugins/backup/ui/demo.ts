import { DAY, daysAgo, DEMO_USER, json } from '@/lib/demo'
import type { Locale } from '@/lib/locale'
import type { DemoRecord, PluginDemo } from '@/lib/plugin-parts'

import type { Backup, BackupSettings, BackupState } from './api'

const MB = 1024 * 1024
const MAKING = 3000
const STEP = 1500

const refuse = (code: string, status = 409) =>
  json({ code, error: 'The demo refused the request.' }, status)

/** At four at night of the site, so many days ago. */
const night = (days: number) => `${daysAgo(days).slice(0, 10)}T19:00:00.000Z`

const records: DemoRecord[] = [
  {
    action: 'downloaded',
    actor: DEMO_USER,
    hours: 30,
    kind: 'personal',
    name: 'backup.downloaded',
    payload: { madeAt: night(2), reason: 'keep' },
  },
  {
    action: 'restored',
    actor: DEMO_USER,
    hours: 52,
    kind: 'change',
    name: 'backup.restored',
    payload: { madeAt: night(4) },
  },
]

const STAYS_ERASED: Record<string, Record<Locale, string>> = {
  members: {
    en: 'members who left or were erased',
    ko: '탈퇴하거나 파기한 회원',
  },
  forms: { en: 'deleted forms and their responses', ko: '지운 폼과 폼 응답' },
  inquiries: { en: 'deleted inquiries', ko: '지운 1:1 문의' },
}

const GOES_BACK: Record<string, Record<Locale, string>> = {
  members: {
    en: 'Members are signed out too, and their passwords and restrictions are those of the backup. Restrict those again whom you restricted after it.',
    ko: '회원도 모두 로그아웃되고, 회원의 비밀번호와 이용 제한도 백업할 때로 돌아갑니다. 백업한 뒤에 제한한 회원은 다시 제한하세요.',
  },
}

export const demo: PluginDemo = (server) => {
  /** What the plugins of this application say. */
  const told = (all: Record<string, Record<Locale, string>>) =>
    Object.entries(all)
      .filter(([name]) => name in server.settings)
      .map(([, what]) => what)
  const settings: BackupSettings = { automatic: true, keep: 14 }
  let work: BackupState['work'] = null
  let last = 0
  const made = (
    kind: Backup['kind'],
    madeAt: string,
    size: number,
    isDamaged = false,
  ) => ({ id: `backup${++last}`, isDamaged, kind, madeAt, size: size * MB })
  let backups = [
    made('automatic', night(1), 482),
    made('manual', daysAgo(1.6), 480),
    made('automatic', night(2), 479, true),
    made('beforeRestore', daysAgo(2.2), 471),
    made('automatic', night(3), 470),
  ]

  const day = (moment: number) =>
    new Date(moment + DAY * 0.375).toISOString().slice(0, 10)
  /** As the server tells it, but with days of 24 hours. */
  const state = (): BackupState => {
    let newer = 0
    return {
      aftermaths: [],
      backups: backups.map((backup) => {
        const at = Date.parse(backup.madeAt)
        const counts =
          settings.automatic && backup.kind === 'automatic' && !backup.isDamaged
        const left = counts ? Math.max(settings.keep - newer++, 1) : 30
        const full = Date.parse(night(0)) + DAY * left
        return { ...backup, goesOn: day(Math.min(at + 30 * DAY, full)) }
      }),
      canRestore: true,
      failed: null,
      failedRestore: null,
      folder: {
        isApart: false,
        isReadable: true,
        path: 'storage/backups',
        state: 'ready',
      },
      lastSuccessAt:
        backups.find(
          ({ isDamaged, kind }) => kind === 'automatic' && !isDamaged,
        )?.madeAt ?? null,
      settings,
      work,
    }
  }

  const add = (kind: Backup['kind']) => {
    backups.unshift(made(kind, new Date().toISOString(), 483))
  }

  /** The demo only shows it, as there is nothing to go back to. */
  let restoring: { began: number } | undefined
  /** Everyone is signed out then. */
  let restored = false
  const progress = () => {
    if (!restoring) return null
    const steps = ['checking', 'files', 'database', 'starting'] as const
    const done = (Date.now() - restoring.began) / STEP
    const step = steps[Math.floor(done)]
    if (step) {
      return { percent: Math.min(99, Math.round(done * 25)), step }
    }
    restoring = undefined
    restored = true
    return null
  }

  return {
    answer: ({ body, method, path }) => {
      if (path === '/api/restore') return json({ restoring: progress() })
      if (!/^\/api\/backup(\/.|$)/.test(path)) return null
      if (restored) return refuse('UNAUTHORIZED', 401)
      const [part = '', id, action] = path.split('/').slice(3)
      if (!part && method === 'POST') {
        if (work) return refuse('BUSY')
        work = 'making'
        setTimeout(() => {
          work = null
          add('manual')
        }, MAKING)
        return json({ room: null })
      }
      if (!part) return json(state())
      if (part === 'settings') {
        if (typeof body.automatic === 'boolean') {
          settings.automatic = body.automatic
        }
        if (typeof body.keep === 'number') settings.keep = body.keep
        return json(settings)
      }
      const backup = backups.find((own) => own.id === (id ?? part))
      const own = backup ?? backups.find((other) => other.id === part)
      if (!own) return refuse('NOT_FOUND', 404)
      if (part === 'downloads') {
        const file = new Blob(['This is only a demo.'], {
          type: 'application/x-tar',
        })
        return json({ address: URL.createObjectURL(file) })
      }
      if (part === 'restores' && action === 'check') {
        return new Promise((answer) => {
          const outlook = {
            advice: [],
            comesBack: [],
            goesBack: told(GOES_BACK),
            missingPlugins: [],
            otherKey: false,
            room: null,
            state: own.isDamaged ? 'damaged' : 'ready',
            staysErased: told(STAYS_ERASED),
            withoutKey: [],
          }
          setTimeout(() => answer(json(outlook)), STEP)
        })
      }
      if (part === 'restores') {
        restoring = { began: Date.now() }
        return json({ id: own.id })
      }
      if (id === 'room') {
        return json({ frees: own.kind === 'automatic' ? 20 * MB : 21 * MB })
      }
      if (method === 'DELETE') {
        backups = backups.filter((other) => other !== own)
        return json({ id: own.id })
      }
      return null
    },
    records,
    widgets: [
      {
        data: () => {
          const at = state().lastSuccessAt
          const on = at ? day(Date.parse(at)).slice(5) : undefined
          return {
            note: on
              ? { en: `Last success ${on}`, ko: `마지막 성공 ${on}` }
              : { en: 'No success yet', ko: '마지막 성공 없음' },
            value: 0,
          }
        },
        id: 'backup.failed-backups',
        path: '/backup',
        title: { en: 'Failed automatic backups', ko: '실패한 자동 백업' },
        unit: { en: 'times', ko: '번' },
      },
    ],
  }
}
