import { DEMO_USER } from '@/lib/demo'
import type { DemoRecord } from '@/lib/plugin-parts'

const about = (
  hours: number,
  action: string,
  name: string,
  number: number,
  more: Partial<DemoRecord> = {},
  payload: Record<string, unknown> = {},
): DemoRecord => ({
  action,
  actor: DEMO_USER,
  hours,
  kind: 'change',
  name: `inquiries.${name}`,
  payload: { number, ...payload },
  ...more,
})
const EDITOR = { actor: 'editor' }

/** What administrators have done with the inquiries of `demo-inquiries.ts`. */
export const demoRecords: DemoRecord[] = [
  about(2, 'sent', 'answered', 811),
  about(2.1, 'viewed', 'viewed', 811, { kind: 'personal' }),
  about(
    2.2,
    'edited',
    'assignee_changed',
    811,
    {},
    {
      from: null,
      to: DEMO_USER,
    },
  ),
  about(16, 'sent', 'answered', 810, EDITOR),
  about(16.2, 'viewed', 'viewed', 810, { ...EDITOR, kind: 'personal' }),
  {
    action: 'downloaded',
    actor: DEMO_USER,
    hours: 26,
    kind: 'personal',
    name: 'inquiries.exported',
    payload: {
      assignee: null,
      count: 3,
      from: null,
      memberId: null,
      reason: 'work',
      reasonDetail: '답하지 못한 문의 확인',
      searched: false,
      state: 'working',
      to: null,
      unassigned: false,
    },
  },
  about(71, 'edited', 'assignee_changed', 808, EDITOR, {
    from: 'editor',
    to: DEMO_USER,
  }),
  about(75.5, 'deleted', 'deleted', 804, { kind: 'personal' }),
  {
    action: 'settingsChanged',
    actor: DEMO_USER,
    hours: 24 * 44,
    kind: 'change',
    name: 'settings.changed',
    payload: {
      changes: [{ after: ['culture@example.com'], before: [], key: 'notify' }],
      plugin: 'inquiries',
    },
  },
]
