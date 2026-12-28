'use client'

import { Text } from '@devup-ui/react'
import { ArrowCounterClockwiseIcon } from '@phosphor-icons/react/dist/ssr/ArrowCounterClockwise'
import { FolderIcon } from '@phosphor-icons/react/dist/ssr/Folder'
import { PlusIcon } from '@phosphor-icons/react/dist/ssr/Plus'
import { WifiSlashIcon } from '@phosphor-icons/react/dist/ssr/WifiSlash'
import { useQuery, useQueryClient } from '@tanstack/react-query'
import { useRouter, useSearchParams } from 'next/navigation'
import { Suspense, useEffect, useState } from 'react'

import { Button } from '@/components/common/Button'
import { NameList } from '@/components/common/NameList'
import { Question } from '@/components/common/Question'
import { useRestoreNote } from '@/components/common/restore-note'
import { PageBody } from '@/components/layout/PageBody'
import { ListMessage } from '@/components/list/ListMessage'
import { ListPages } from '@/components/list/ListPages'
import { ContentRequestError, forgetLists } from '@/lib/content'
import { beside, focusFirst } from '@/lib/focus'
import { useMoveOn } from '@/lib/leave'
import { useLocale } from '@/lib/locale'
import { changedFields, useMakeOnce } from '@/lib/make-once'
import { changedNames, nameOf, type Names } from '@/lib/names'
import { siteLanguagesQuery } from '@/lib/site'
import { dismissError, showToast } from '@/lib/toast'
import { parts as consents } from '@/plugin-parts/consent'

import {
  newAddress,
  POLICIES_PATH,
  policiesQuery,
  type PolicyKind,
  request,
} from './api'
import { KindDialog } from './KindDialog'
import { policiesText } from './policies-text'
import { PolicyEditor } from './PolicyEditor'
import { PolicyRows } from './PolicyRows'

const [consent] = Object.values(consents)

/** The policies of the site, or the version that `edit` names. */
export function Policies() {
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
  // The list and the editor are two screens at one path.
  useEffect(() => dismissError, [edit])
  if (edit === null) return <PolicyList />
  const [from, kind] = [params.get('from'), params.get('kind')]
  return (
    <PolicyEditor
      key={[edit, kind, from].join()}
      from={from}
      id={edit === 'new' ? null : edit}
      kindId={kind}
      language={params.get('lang')}
      onClose={() => moveOn(POLICIES_PATH)}
    />
  )
}

/** What people are asked about a kind is saved after it. */
async function withChoice(kind: PolicyKind, choice?: string) {
  if (choice) await consent?.saveKind(kind.id, choice)
  return kind
}

/** Figma: SI-04 (10:36610). */
function PolicyList() {
  const locale = useLocale()
  const text = policiesText(locale)
  const { kind: words } = text
  const router = useRouter()
  const client = useQueryClient()
  const { data: kinds, error, refetch } = useQuery(policiesQuery)
  const languages = useQuery(siteLanguagesQuery).data ?? ['ko']
  const { warning } = useRestoreNote(locale)
  const [asking, setAsking] = useState<
    { kind: PolicyKind; what: 'delete' | 'rename' } | { what: 'add' } | null
  >(null)
  const [busy, setBusy] = useState(false)
  const once = useMakeOnce<{ choice?: string; names: Names; slug: string }>(
    policiesQuery.queryKey,
  )

  const close = () => setAsking(null)
  const reload = async () => {
    forgetLists(client)
    await client.invalidateQueries({ queryKey: policiesQuery.queryKey })
  }

  const save = async (
    names: Names,
    slug: string,
    choice?: string,
    kind?: PolicyKind,
  ) => {
    try {
      const saved = await (kind
        ? request<PolicyKind>(`/${kind.id}`, 'PATCH', {
            names: changedNames(kind.names, names),
            ...(slug !== kind.slug && { slug }),
          }).then((changed) => withChoice(changed, choice))
        : once.make(
            { choice, names, slug },
            {
              changed: changedFields,
              create: async (_, number) => {
                const made = await request<PolicyKind>(
                  '',
                  'POST',
                  { names, slug },
                  number,
                )
                return withChoice(made, choice).catch((cause: unknown) => {
                  // The kind is there by now, whatever has become of the rest.
                  throw new Error('Only saved in part', { cause })
                })
              },
              goOn: async (id, { choice: _, ...changes }) =>
                withChoice(
                  await request<PolicyKind>(`/${id}`, 'PATCH', changes),
                  choice,
                ),
            },
          ))
      await reload()
      close()
      showToast(kind ? words.changed : words.added)
      if (!kind) router.push(newAddress(saved.id))
    } catch (cause) {
      const code = cause instanceof ContentRequestError && cause.body.code
      if (code === 'DUPLICATE_SLUG') return false
      showToast(text.saveFailed, 'error')
      // Someone has put a version in force since, or was faster.
      await reload()
    }
    return true
  }
  const remove = async ({ id }: PolicyKind) => {
    if (busy) return
    setBusy(true)
    const after = beside(kinds?.map((one) => one.id) ?? [], id)
    let gone = true
    try {
      await request(`/${id}`, 'DELETE')
      showToast(words.deleted)
    } catch (cause) {
      gone = cause instanceof ContentRequestError && cause.status === 404
      if (!gone) showToast(text.deleteFailed, 'error')
    }
    await reload()
    setBusy(false)
    close()
    const next = gone ? after : id
    focusFirst([
      `#policy-row-${next}`,
      `#policy-card-${next}`,
      '[data-add="policy"]',
    ])
  }

  const addButton = (
    <Button
      data-add="policy"
      icon={<PlusIcon aria-hidden="true" size={20} />}
      onClick={() => {
        once.forget()
        setAsking({ what: 'add' })
      }}
    >
      {text.add}
    </Button>
  )
  const message =
    error && !kinds ? (
      <ListMessage
        failed
        icon={<WifiSlashIcon size={24} />}
        title={text.failed}
      >
        <Button
          icon={<ArrowCounterClockwiseIcon aria-hidden="true" size={20} />}
          onClick={() => void refetch()}
          variant="secondary"
        >
          {text.retry}
        </Button>
      </ListMessage>
    ) : kinds?.length === 0 ? (
      <ListMessage icon={<FolderIcon size={24} />} title={text.empty}>
        {addButton}
      </ListMessage>
    ) : undefined
  const renamed = asking?.what === 'rename' ? asking.kind : undefined
  const deleted = asking?.what === 'delete' ? asking.kind : undefined

  return (
    <PageBody action={addButton} title={text.title}>
      {kinds && kinds.length > 0 && (
        <Text
          color="$caption"
          display={['block', 'none']}
          textAlign="right"
          typography="caption"
        >
          {text.total(kinds.length)}
        </Text>
      )}
      <PolicyRows
        kinds={kinds}
        languages={languages}
        message={message}
        onDelete={(kind) => setAsking({ kind, what: 'delete' })}
        onRename={(kind) => setAsking({ kind, what: 'rename' })}
        text={text}
      />
      {kinds && kinds.length > 0 && (
        <ListPages
          onChange={() => {}}
          page={1}
          pageSize={kinds.length}
          total={kinds.length}
          totalText={text.total(kinds.length)}
        />
      )}
      {(asking?.what === 'add' || renamed) && (
        <KindDialog
          kind={renamed}
          languages={languages}
          onClose={close}
          onSave={(names, slug, choice) => save(names, slug, choice, renamed)}
          text={text}
        />
      )}
      {deleted && (
        <Question
          busy={busy}
          cancel={text.cancel}
          confirm={text.delete}
          danger
          onClose={close}
          onConfirm={() => void remove(deleted)}
          title={words.deleteTitle}
        >
          <NameList
            more={String}
            names={[nameOf(deleted.names, locale, languages[0])]}
          />
          <Text color="$text" typography="body" wordBreak="keep-all">
            {[
              deleted.next &&
                words.deleteWith(deleted.next.number, deleted.next.status),
              warning,
            ]
              .filter(Boolean)
              .join(' ')}
          </Text>
        </Question>
      )}
    </PageBody>
  )
}
