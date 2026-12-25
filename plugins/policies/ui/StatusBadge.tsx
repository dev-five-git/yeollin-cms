import { Badge } from '@/components/common/Badge'

import type { PolicyStatus } from './api'
import type { PoliciesText } from './policies-text'

/** How far a version is. */
export function StatusBadge({
  status,
  text,
}: {
  status: PolicyStatus
  text: PoliciesText
}) {
  const tone = {
    draft: 'neutral',
    inForce: 'success',
    past: 'neutral',
    planned: 'primary',
  } as const
  return <Badge tone={tone[status]}>{text.status[status]}</Badge>
}
