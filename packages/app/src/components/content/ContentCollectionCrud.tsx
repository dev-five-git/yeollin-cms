'use client'

import { usePathname, useSearchParams } from 'next/navigation'
import { Suspense, useEffect } from 'react'

import { useMoveOn } from '@/lib/leave'
import { dismissError } from '@/lib/toast'

import { ContentEditor } from './ContentEditor'
import { ContentList } from './ContentList'
import type { ContentFieldSchema } from './FieldEditor'

export type { ContentFieldSchema } from './FieldEditor'

interface ContentCollectionCrudProps {
  apiPath: string
  defaultValue: Record<string, unknown>
  label: string
  labelKo?: string
  schema: ContentFieldSchema
}

export function ContentCollectionCrud(props: ContentCollectionCrudProps) {
  return (
    // The conditions in the address are only known in the browser.
    <Suspense>
      <Collection {...props} />
    </Suspense>
  )
}

/**
 * The list, or the entry named by `edit`, which opens in the language `lang`. The
 * list keeps its conditions.
 */
function Collection({
  apiPath,
  defaultValue,
  label,
  labelKo,
  schema,
}: ContentCollectionCrudProps) {
  const moveOn = useMoveOn()
  const pathname = usePathname()
  const params = useSearchParams()
  const edit = params.get('edit')
  const editing = edit !== null
  // The list and the editor are two screens at one path.
  useEffect(() => dismissError, [editing])

  const address = (id: string | null) => {
    const next = new URLSearchParams(params)
    next.delete('lang')
    if (id === null) next.delete('edit')
    else next.set('edit', id)
    const query = next.toString()
    return query ? `${pathname}?${query}` : pathname
  }

  if (edit === null) {
    return (
      <ContentList
        addressOf={address}
        apiPath={apiPath}
        label={label}
        labelKo={labelKo}
      />
    )
  }
  return (
    <ContentEditor
      key={edit}
      apiPath={apiPath}
      defaultValue={defaultValue}
      id={edit === 'new' ? null : edit}
      label={label}
      labelKo={labelKo}
      language={params.get('lang')}
      listAddress={address(null)}
      onClose={() => moveOn(address(null))}
      onCreated={(id) => moveOn(address(id))}
      schema={schema}
    />
  )
}
