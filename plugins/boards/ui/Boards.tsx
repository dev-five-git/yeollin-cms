'use client'

import { useSearchParams } from 'next/navigation'
import { Suspense, useEffect } from 'react'

import { useMoveOn } from '@/lib/leave'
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
  const moveOn = useMoveOn()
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
      onClose={() => moveOn(BOARDS_PATH)}
    />
  )
}
