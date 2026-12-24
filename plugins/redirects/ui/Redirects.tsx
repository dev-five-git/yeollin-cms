'use client'

import { Box, Flex, Text, VStack } from '@devup-ui/react'
import { ArrowCounterClockwiseIcon } from '@phosphor-icons/react/dist/ssr/ArrowCounterClockwise'
import { FolderIcon } from '@phosphor-icons/react/dist/ssr/Folder'
import { MagnifyingGlassIcon } from '@phosphor-icons/react/dist/ssr/MagnifyingGlass'
import { PlusIcon } from '@phosphor-icons/react/dist/ssr/Plus'
import { WifiSlashIcon } from '@phosphor-icons/react/dist/ssr/WifiSlash'
import { useQuery, useQueryClient } from '@tanstack/react-query'
import { useState } from 'react'

import { Button } from '@/components/common/Button'
import { usePlugins } from '@/components/layout/build-context'
import { PageBody } from '@/components/layout/PageBody'
import { listText } from '@/components/list/list-text'
import { ListMessage } from '@/components/list/ListMessage'
import { ListPages } from '@/components/list/ListPages'
import { ListTools } from '@/components/list/ListTools'
import { PAGE_SIZES } from '@/lib/list-query'
import { useLocale } from '@/lib/locale'
import { showToast } from '@/lib/toast'

import {
  changeRedirect,
  deleteRedirect,
  type Redirect,
  type RedirectConditions,
  RedirectError,
  redirectListKey,
  redirectsQuery,
} from './api'
import { DeleteRedirect } from './DeleteRedirect'
import { RedirectDialog } from './RedirectDialog'
import { RedirectRows } from './RedirectRows'
import { redirectsText, refusalOf } from './redirects-text'

/** Old addresses that lead to new ones. Figma: SI-06 (10:39087). */
export function Redirects() {
  const locale = useLocale()
  const text = redirectsText(locale)
  const words = listText(locale)
  const client = useQueryClient()
  // Pages have old addresses of their own.
  const hasPages = usePlugins().some(({ collections = [] }) =>
    collections.some(({ name }) => name === 'pages'),
  )
  const [conditions, setConditions] = useState<RedirectConditions>({
    page: 1,
    pageSize: PAGE_SIZES[0],
    search: '',
  })
  const { data, error, isPlaceholderData, refetch } = useQuery(
    redirectsQuery(conditions),
  )
  /** A redirect to change, or a new one. */
  const [editing, setEditing] = useState<Redirect | 'new' | null>(null)
  const [deleting, setDeleting] = useState<Redirect | null>(null)
  const [busy, setBusy] = useState(false)
  /** Switches that show already what the server is still to confirm. */
  const [switched, setSwitched] = useState<Record<string, boolean>>({})

  const total = data?.total ?? 0
  const rows = data?.redirects.map((redirect) => ({
    ...redirect,
    enabled: switched[redirect.id] ?? redirect.enabled,
  }))

  /** Other conditions start at the first page again. */
  const change = (next: Partial<RedirectConditions>) =>
    setConditions({ ...conditions, page: 1, ...next })

  // The last page may be gone after deleting.
  const lastPage = Math.max(1, Math.ceil(total / conditions.pageSize))
  const outside =
    Boolean(data) && !isPlaceholderData && conditions.page > lastPage
  if (outside) setConditions({ ...conditions, page: lastPage })

  const reload = () => client.invalidateQueries({ queryKey: redirectListKey })

  const use = async ({ id }: Redirect, enabled: boolean) => {
    if (id in switched) return
    setSwitched((current) => ({ ...current, [id]: enabled }))
    try {
      await changeRedirect(id, { enabled })
      showToast(text.saved)
    } catch (cause) {
      const answer =
        cause instanceof RedirectError ? cause : new RedirectError(0)
      if (answer.status === 404) showToast(text.gone, 'info')
      else {
        const refusal = refusalOf(answer, text)
        showToast(
          refusal ? `${text.notOn} ${refusal}` : text.saveFailed,
          'error',
        )
      }
    }
    await reload()
    setSwitched(({ [id]: _, ...others }) => others)
  }

  const remove = async () => {
    if (!deleting || busy) return
    setBusy(true)
    try {
      await deleteRedirect(deleting.id).catch((cause: unknown) => {
        // Someone else was faster.
        if (!(cause instanceof RedirectError && cause.status === 404)) {
          throw cause
        }
      })
      await reload()
      showToast(text.deleted)
    } catch {
      showToast(text.deleteFailed, 'error')
    }
    setBusy(false)
    setDeleting(null)
  }

  const addButton = (
    <Button
      icon={<PlusIcon aria-hidden="true" size={20} />}
      onClick={() => setEditing('new')}
    >
      {text.add}
    </Button>
  )

  const message =
    error && !data ? (
      <ListMessage
        failed
        icon={<WifiSlashIcon size={24} />}
        title={words.failed}
      >
        <Button
          icon={<ArrowCounterClockwiseIcon aria-hidden="true" size={20} />}
          onClick={() => void refetch()}
          variant="secondary"
        >
          {words.retry}
        </Button>
      </ListMessage>
    ) : data && total === 0 && !isPlaceholderData ? (
      conditions.search ? (
        <ListMessage
          icon={<MagnifyingGlassIcon size={24} />}
          title={words.none}
        >
          <Button onClick={() => change({ search: '' })} variant="secondary">
            {words.clear}
          </Button>
        </ListMessage>
      ) : (
        <ListMessage icon={<FolderIcon size={24} />} title={text.empty}>
          {addButton}
        </ListMessage>
      )
    ) : null

  return (
    <PageBody action={addButton} title={text.title}>
      <VStack gap="16px" mt={['0', '-8px']}>
        <Text
          color="$caption"
          mb={['0', '8px']}
          typography="caption"
          wordBreak="keep-all"
        >
          {[text.note, ...(hasPages ? [text.noteOnPages] : [])].join(' ')}
        </Text>
        <ListTools
          filters={[]}
          onChange={() => change({ search: '' })}
          onSearch={(search) => change({ search })}
          placeholder={text.search}
          search={conditions.search}
        />
        {total > 0 && (
          <Flex display={['flex', 'none']} justifyContent="flex-end">
            <Text color="$caption" typography="caption">
              {text.total(total)}
            </Text>
          </Flex>
        )}
        {message ? (
          <Box
            bg="$containerBackground"
            border="solid 1px $borderLight"
            borderRadius="12px"
          >
            {message}
          </Box>
        ) : (
          <Box
            aria-busy={!data || isPlaceholderData}
            aria-label={data ? undefined : words.loading}
            opacity={isPlaceholderData ? 0.6 : 1}
          >
            <RedirectRows
              onDelete={setDeleting}
              onEdit={setEditing}
              onUse={(redirect, enabled) => void use(redirect, enabled)}
              rows={rows}
              text={text}
            />
          </Box>
        )}
        {total > 0 && (
          <ListPages
            onChange={(page) => change({ page })}
            onPageSize={(pageSize) => change({ pageSize })}
            page={conditions.page}
            pageSize={conditions.pageSize}
            total={total}
            totalText={text.total(total)}
          />
        )}
      </VStack>
      {editing && (
        <RedirectDialog
          onClose={() => setEditing(null)}
          onGone={() => {
            setEditing(null)
            showToast(text.gone, 'info')
            void reload()
          }}
          onSaved={() => {
            showToast(editing === 'new' ? text.added : text.saved)
            setEditing(null)
            void reload()
          }}
          redirect={editing === 'new' ? undefined : editing}
          text={text}
        />
      )}
      {deleting && (
        <DeleteRedirect
          busy={busy}
          onClose={() => setDeleting(null)}
          onConfirm={() => void remove()}
          redirect={deleting}
          text={text}
        />
      )}
    </PageBody>
  )
}
