'use client'

import { Text } from '@devup-ui/react'
import { useQueryClient } from '@tanstack/react-query'
import { useState } from 'react'

import { NameList } from '@/components/common/NameList'
import { Question } from '@/components/common/Question'
import { ContentRequestError } from '@/lib/content'
import { focusAt } from '@/lib/focus'
import { showToast } from '@/lib/toast'

import { deleteMemo, type Memo, memosQuery } from './api'
import type { MemosText } from './memos-text'

/** Asks before a memo is gone. Memos do not go to the trash. */
export function DeleteMemo({
  index,
  memo: { id, title },
  onClose,
  text,
}: {
  /** Its place in the list. The one that takes it gets the focus. */
  index: number
  memo: Memo
  onClose: () => void
  text: MemosText
}) {
  const client = useQueryClient()
  const [busy, setBusy] = useState(false)

  const remove = async () => {
    if (busy) return
    setBusy(true)
    try {
      await deleteMemo(id).catch((cause: unknown) => {
        // Someone else was faster.
        if (cause instanceof ContentRequestError && cause.status === 404) return
        throw cause
      })
      await client.invalidateQueries(memosQuery)
      showToast(text.deleted)
      onClose()
      focusAt('[data-delete]', index, 'main button')
    } catch {
      showToast(text.deleteFailed, 'error')
      setBusy(false)
    }
  }

  return (
    <Question
      busy={busy}
      cancel={text.cancel}
      confirm={text.delete}
      danger
      onClose={onClose}
      onConfirm={() => void remove()}
      title={text.deleteTitle(title)}
    >
      <NameList more={String} names={[title]} />
      <Text color="$text" typography="body" wordBreak="keep-all">
        {text.undone}
      </Text>
    </Question>
  )
}
