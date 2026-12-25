'use client'

import { Text } from '@devup-ui/react'
import { PencilSimpleIcon } from '@phosphor-icons/react/dist/ssr/PencilSimple'
import { PlusIcon } from '@phosphor-icons/react/dist/ssr/Plus'
import { TrashIcon } from '@phosphor-icons/react/dist/ssr/Trash'
import { useQuery, useQueryClient } from '@tanstack/react-query'
import { useRouter } from 'next/navigation'
import { useState } from 'react'

import type { SheetAction } from '@/components/common/ActionSheet'
import { Button } from '@/components/common/Button'
import { NameList } from '@/components/common/NameList'
import { Question } from '@/components/common/Question'
import { PageBody } from '@/components/layout/PageBody'
import {
  ArrangedList,
  type ArrangedRow,
} from '@/components/settings/ArrangedList'
import { MenuCard } from '@/components/settings/MenuCard'
import { useMenuSwitch } from '@/components/settings/use-menu-switch'
import { ContentRequestError } from '@/lib/content'
import { beside, focusFirst } from '@/lib/focus'
import { useLocale } from '@/lib/locale'
import { showToast } from '@/lib/toast'

import {
  BANNERS_PATH,
  bannersKey,
  type Position,
  positionsQuery,
  request,
} from './api'
import { bannersText } from './banners-text'
import { KeptPosition, PositionDialog } from './PositionDialogs'

interface Row extends ArrangedRow {
  position: Position
}

/** Where the site shows banners. What people change here is saved at once. Figma: CT-16 (263:84779). */
export function Positions() {
  const text = bannersText(useLocale())
  const words = text.positions
  const client = useQueryClient()
  const router = useRouter()
  const inMenu = useMenuSwitch('banners', text.saveFailed)
  const { data: positions, error, refetch } = useQuery(positionsQuery)
  const [asking, setAsking] = useState<
    | { position: Position; what: 'delete' | 'kept' | 'rename' }
    | { what: 'add' }
    | null
  >(null)
  const [busy, setBusy] = useState(false)

  const close = () => setAsking(null)
  const reload = () => client.invalidateQueries({ queryKey: bannersKey })

  const move = async (position: Position, by: -1 | 1) => {
    if (busy) return
    setBusy(true)
    try {
      await request(`/positions/${position.id}/move`, 'POST', { up: by < 0 })
    } catch {
      showToast(text.saveFailed, 'error')
    }
    await reload()
    setBusy(false)
  }

  const remove = async (position: Position) => {
    if (busy) return
    setBusy(true)
    let next: typeof asking = null
    let gone = false
    try {
      await request(`/positions/${position.id}`, 'DELETE')
      showToast(words.deleted)
      gone = true
    } catch (cause) {
      const status = cause instanceof ContentRequestError ? cause.status : 0
      if (status === 409) {
        // Someone has put a banner there in the meantime, or deleted the others.
        const now = (await refetch()).data?.find(({ id }) => id === position.id)
        next = { position: now ?? position, what: 'kept' }
      } else if (status !== 404) showToast(text.deleteFailed, 'error')
    }
    const after = beside(positions?.map(({ id }) => id) ?? [], position.id)
    await reload()
    setBusy(false)
    setAsking(next)
    if (gone) {
      focusFirst([`#position-row-${after}`, `#position-card-${after}`])
    }
  }

  const actionsOf = ({ position }: Row): [SheetAction, SheetAction] => {
    const stays =
      position.banners + position.inTrash > 0 || positions?.length === 1
    return [
      {
        icon: <PencilSimpleIcon size={20} />,
        label: words.rename,
        onSelect: () => setAsking({ position, what: 'rename' }),
      },
      {
        danger: true,
        icon: <TrashIcon size={20} />,
        label: text.delete,
        onSelect: () =>
          setAsking({ position, what: stays ? 'kept' : 'delete' }),
      },
    ]
  }

  return (
    <PageBody
      action={
        <Button
          icon={<PlusIcon aria-hidden="true" size={20} />}
          onClick={() => setAsking({ what: 'add' })}
        >
          {words.add}
        </Button>
      }
      back={{ href: BANNERS_PATH, label: text.back }}
      title={text.settings}
    >
      <MenuCard inMenu={inMenu} />
      <ArrangedList
        actionsOf={actionsOf}
        columns={{ count: text.noun, name: text.position }}
        failed={Boolean(error && !positions)}
        help={words.help}
        id="position"
        onMove={({ position }, by) => void move(position, by)}
        onRetry={() => void refetch()}
        rows={positions?.map((position) => ({
          count: {
            alone: words.bannersOf(position.banners),
            column: words.banners(position.banners),
          },
          id: position.id,
          name: position.name,
          note: position.slug,
          position,
        }))}
        text={text}
        title={words.title}
      />
      {asking?.what === 'add' && (
        <PositionDialog onClose={close} onSaved={reload} text={text} />
      )}
      {asking?.what === 'rename' && (
        <PositionDialog
          onClose={close}
          onSaved={reload}
          position={asking.position}
          text={text}
        />
      )}
      {asking?.what === 'kept' && (
        <KeptPosition
          onClose={close}
          only={positions?.length === 1}
          onShow={() =>
            router.push(`${BANNERS_PATH}?position=${asking.position.slug}`)
          }
          onShowTrash={() => router.push('/trash')}
          position={asking.position}
          text={text}
        />
      )}
      {asking?.what === 'delete' && (
        <Question
          busy={busy}
          cancel={text.cancel}
          confirm={text.delete}
          danger
          onClose={close}
          onConfirm={() => void remove(asking.position)}
          title={words.deleteTitle}
        >
          <NameList more={String} names={[asking.position.name]} />
          <Text color="$text" typography="body" wordBreak="keep-all">
            {words.deleteText(asking.position.slug)}
          </Text>
        </Question>
      )}
    </PageBody>
  )
}
