'use client'

import { Text } from '@devup-ui/react'
import { useQueries } from '@tanstack/react-query'

import { useLocale } from '@/lib/locale'
import type { PluginAccount } from '@/lib/plugin-parts'

import { inquiriesQuery, NO_CONDITIONS } from './api'
import { inquiriesText } from './inquiries-text'

/** How many inquiries nobody looks after once an account is gone. Figma: 238:60719. */
const DeleteNote: PluginAccount['DeleteNote'] = ({ username }) => {
  const text = inquiriesText(useLocale())
  // Those that are done keep whoever has done them.
  const open = useQueries({
    queries: (['received', 'working'] as const).map((state) =>
      inquiriesQuery({ ...NO_CONDITIONS, assignee: username, state }, 1, 1),
    ),
  })
  const failed = open.some(({ data, error }) => error && !data)
  if (!failed && open.some(({ data }) => !data)) return null
  const count = open.reduce((sum, { data }) => sum + (data?.total ?? 0), 0)
  if (!failed && count === 0) return null
  return (
    <Text color="$text" typography="body" wordBreak="keep-all">
      {text.leftOpen(failed ? undefined : count)}
    </Text>
  )
}

export const account: PluginAccount = { DeleteNote }
