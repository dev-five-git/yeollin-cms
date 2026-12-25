import { parts } from '@/plugin-parts/activity'

import { AUDIT_ACTIONS, type AuditAction, type RecordKind } from './api'

/** Only happens where a plugin of the build says so in its `activity`. */
const RARE: readonly AuditAction[] = [
  'reviewRequested',
  'reviewCancelled',
  'approved',
  'rejected',
  'editsDropped',
  'sent',
]

/** What the filter offers for a kind, without what cannot happen in this build. */
export const actionsOf = (kind: RecordKind): readonly AuditAction[] =>
  AUDIT_ACTIONS[kind].filter(
    (action) =>
      !RARE.includes(action) ||
      Object.values(parts).some(({ actions }) => actions?.includes(action)),
  )
