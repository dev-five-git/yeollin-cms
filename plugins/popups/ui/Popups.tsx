'use client'

import { ChatCircleTextIcon } from '@phosphor-icons/react/dist/ssr/ChatCircleText'
import { useQuery } from '@tanstack/react-query'
import { useSearchParams } from 'next/navigation'
import { Suspense, useEffect } from 'react'

import { SHOWINGS } from '@/components/shown/shown'
import { ShownList } from '@/components/shown/ShownList'
import { ImagePicker } from '@/lib/images'
import { useMoveOn } from '@/lib/leave'
import { useListQuery } from '@/lib/list-query'
import { useLocale } from '@/lib/locale'
import { dismissError } from '@/lib/toast'

import { POPUPS_PATH, popupsKey, popupsQuery, request } from './api'
import { DisplayCard } from './DisplayCard'
import { PopupEditor } from './PopupEditor'
import { popupsText } from './popups-text'

/** The popups of the site, or the one that `edit` names. */
export function Popups() {
  return (
    // The address is only known in the browser.
    <Suspense>
      <Screen />
    </Suspense>
  )
}

function Screen() {
  const moveOn = useMoveOn()
  const params = useSearchParams()
  const edit = params.get('edit')
  const editing = edit !== null
  // The list and the editor are two screens at one path.
  useEffect(() => dismissError, [editing])

  if (edit === null) return <PopupList />
  const rest = new URLSearchParams(params)
  rest.delete('edit')
  rest.delete('lang')
  const list = rest.size > 0 ? `${POPUPS_PATH}?${rest}` : POPUPS_PATH
  return (
    <PopupEditor
      key={edit}
      id={edit === 'new' ? null : edit}
      language={params.get('lang')}
      listAddress={list}
      onClose={() => moveOn(list)}
    />
  )
}

/** Figma: CT-11 (10:31842). */
function PopupList() {
  const text = popupsText(useLocale())
  const { change, query } = useListQuery<'showing'>({ filters: ['showing'] })
  const showing = SHOWINGS.find((state) => state === query.showing) ?? ''
  const { data, error, refetch } = useQuery(popupsQuery({ ...query, showing }))

  const addressOf = (id: string) => {
    const next = new URLSearchParams({ edit: id })
    if (showing) next.set('showing', showing)
    if (query.page > 1) next.set('page', String(query.page))
    return `${POPUPS_PATH}?${next}`
  }

  return (
    <ShownList
      above={!(error && !data) && <DisplayCard saved={data?.display} />}
      addressOf={addressOf}
      change={change}
      empty={text.empty}
      emptyIcon={<ChatCircleTextIcon size={24} />}
      failed={Boolean(error && !data)}
      id="popup"
      listKey={popupsKey}
      nameOf={({ title }) => title}
      noteOf={({ fields, showing: state }) =>
        !ImagePicker && fields.kind === 'image' && state === 'shown'
          ? text.unseen.note
          : ''
      }
      onRetry={() => void refetch()}
      query={{ ...query, showing }}
      request={request}
      rows={data?.popups}
      text={text}
      total={data?.total}
    />
  )
}
