'use client'

import { Box } from '@devup-ui/react'
import { useQuery } from '@tanstack/react-query'

import { Alert } from '@/components/common/Alert'
import { accountNameQuery } from '@/lib/content-edit'
import { timeAt } from '@/lib/days'

import type { ShownItem } from './shown'
import type { ShownText } from './shown-text'

/** Why the site does not show it, if its days are over or someone has stopped it. */
export function ShownNotice({
  id,
  item: { endsOn, stopped },
  text: { notices },
  timeZone,
  today,
}: {
  /** Begins the ID of the notice. */
  id: string
  item: ShownItem
  text: ShownText
  timeZone: string
  today: string
}) {
  const stopper = useQuery({
    ...accountNameQuery(stopped?.by ?? ''),
    enabled: Boolean(stopped),
  }).data

  const over = Boolean(endsOn && endsOn < today)
  const until = endsOn ?? ''
  const notice = (() => {
    if (!stopped) return over ? [notices.over(until), notices.overNote] : null
    if (over && !stopped.restored) {
      return [notices.stoppedOver(until), notices.stoppedOverNote]
    }
    const when = [timeAt(stopped.at, timeZone), stopper ?? ''] as const
    return [
      stopped.restored ? notices.restored(...when) : notices.stopped(...when),
      over ? notices.stoppedOverNote : notices.stoppedNote,
    ]
  })()
  if (!notice) return null
  return (
    <Box id={`${id}-notice`} outline="none" tabIndex={-1}>
      <Alert description={notice[1]} title={notice[0]} tone="info" />
    </Box>
  )
}
