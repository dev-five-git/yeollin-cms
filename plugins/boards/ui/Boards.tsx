'use client'

import { useRouter, useSearchParams } from 'next/navigation'
import { Suspense, useEffect } from 'react'

import { dismissError } from '@/lib/toast'

import { BoardEditor } from './BoardEditor'
import { BoardList } from './BoardList'

export const BOARDS_PATH = '/boards/settings'

/** Every board, or the settings of the one that `edit` names in the address. */
export function Boards() {
  return (
    // The address is only known in the browser.
    <Suspense>
      <Screen />
    </Suspense>
  )
}

function Screen() {
  const router = useRouter()
  const edit = useSearchParams().get('edit')
  const editing = edit !== null
  // The list and the editor are two screens at one path.
  useEffect(() => dismissError, [editing])

  if (edit === null) return <BoardList path={BOARDS_PATH} />
  return (
    <BoardEditor
      key={edit}
      id={edit === 'new' ? null : edit}
      listAddress={BOARDS_PATH}
      onClose={() => router.push(BOARDS_PATH)}
    />
  )
}
