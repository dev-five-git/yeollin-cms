'use client'

import { Box, css, Flex, Text, VStack } from '@devup-ui/react'
import { ArrowCounterClockwiseIcon } from '@phosphor-icons/react/dist/ssr/ArrowCounterClockwise'
import { CopyIcon } from '@phosphor-icons/react/dist/ssr/Copy'
import { DotsThreeVerticalIcon } from '@phosphor-icons/react/dist/ssr/DotsThreeVertical'
import { FolderIcon } from '@phosphor-icons/react/dist/ssr/Folder'
import { MagnifyingGlassIcon } from '@phosphor-icons/react/dist/ssr/MagnifyingGlass'
import { PlusIcon } from '@phosphor-icons/react/dist/ssr/Plus'
import { TrashIcon } from '@phosphor-icons/react/dist/ssr/Trash'
import { WifiSlashIcon } from '@phosphor-icons/react/dist/ssr/WifiSlash'
import { useQuery, useQueryClient } from '@tanstack/react-query'
import Link from 'next/link'
import { useRouter } from 'next/navigation'
import { type MouseEvent, useState } from 'react'

import { ActionMenu } from '@/components/common/ActionMenu'
import { Badge } from '@/components/common/Badge'
import { Button } from '@/components/common/Button'
import { IconButton } from '@/components/common/IconButton'
import { Skeleton } from '@/components/common/Skeleton'
import { PageBody } from '@/components/layout/PageBody'
import { listText } from '@/components/list/list-text'
import { ListMessage } from '@/components/list/ListMessage'
import { ListTools } from '@/components/list/ListTools'
import { useLocale } from '@/lib/locale'
import { pressTitle } from '@/lib/press-title'
import { showToast } from '@/lib/toast'

import {
  deleteForm,
  type Form,
  FormRequestError,
  formsQuery,
  submissionListKey,
} from './api'
import { DeleteForm } from './DeleteForm'
import { formText } from './form-text'

const cell = {
  borderBottom: 'solid 1px $borderLight',
  px: '16px',
  py: '8px',
  textAlign: 'left',
} as const

/** Enough of the public ID to tell forms apart. Copying gives all of it. */
const ID_CHARACTERS = 8

const responsesOf = (form: Form) => `/forms/submissions?form=${form.id}`

/** Every form of the site. Figma: EN-03 (10:14966). */
export function FormList({
  addressOf,
  onSearch,
  search,
}: {
  /** Address of a form, or of a new one, that leads back to this list. */
  addressOf: (id: string) => string
  onSearch: (search: string) => void
  search: string
}) {
  const locale = useLocale()
  const text = formText(locale)
  const words = listText(locale)
  const router = useRouter()
  const client = useQueryClient()
  const { data, error, refetch } = useQuery({
    ...formsQuery,
    // Responses come in all the time.
    staleTime: 0,
  })
  const [deleting, setDeleting] = useState<Form | null>(null)
  const [busy, setBusy] = useState(false)

  const wanted = search.toLowerCase()
  const forms = (data ?? []).filter(({ name }) =>
    name.toLowerCase().includes(wanted),
  )

  const copy = async (form: Form) => {
    try {
      await navigator.clipboard.writeText(form.id)
      showToast(text.copied)
    } catch {
      showToast(text.copyFailed, 'error')
    }
  }

  const remove = async () => {
    if (!deleting || busy) return
    setBusy(true)
    try {
      await deleteForm(deleting.id).catch((cause: unknown) => {
        // Someone else was faster.
        if (!(cause instanceof FormRequestError && cause.missing)) {
          throw cause
        }
      })
      void client.invalidateQueries({ queryKey: submissionListKey })
      await refetch()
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
      onClick={() => router.push(addressOf('new'))}
    >
      {text.add}
    </Button>
  )
  const nameLink = (form: Form) => (
    <Link
      className={css({
        _focusVisible: { boxShadow: '0 0 0 2px $primary', outline: 'none' },
        _hover: { textDecoration: 'underline' },
        borderRadius: '4px',
        color: '$title',
        display: 'block',
        overflow: 'hidden',
        textDecoration: 'none',
        textOverflow: 'ellipsis',
        typography: 'body600',
        whiteSpace: ['normal', 'nowrap'],
      })}
      href={addressOf(form.id)}
    >
      {form.name}
    </Link>
  )
  const state = (form: Form) => (
    <Badge tone={form.enabled ? 'success' : 'neutral'}>
      {form.enabled ? text.receiving : text.closed}
    </Badge>
  )
  const responsesButton = (form: Form) => (
    <Button
      aria-label={text.viewOf(form.name)}
      onClick={() => router.push(responsesOf(form))}
      size="sm"
      variant="secondary"
    >
      {text.view}
    </Button>
  )
  const menu = (form: Form, place: 'card' | 'row') => {
    const removal = {
      danger: true,
      icon: <TrashIcon size={20} />,
      label: text.delete,
      onSelect: () => setDeleting(form),
    }
    return (
      <ActionMenu
        actions={[removal]}
        id={`form-${place}-${form.id}`}
        label={text.menuOf(form.name)}
        mobileActions={[
          {
            icon: <CopyIcon size={20} />,
            label: text.copy,
            onSelect: () => void copy(form),
          },
          removal,
        ]}
      >
        {(trigger) => (
          <IconButton {...trigger} aria-label={text.menuOf(form.name)}>
            <DotsThreeVerticalIcon aria-hidden="true" size={20} />
          </IconButton>
        )}
      </ActionMenu>
    )
  }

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
    ) : data && forms.length === 0 ? (
      data.length > 0 ? (
        <ListMessage
          icon={<MagnifyingGlassIcon size={24} />}
          title={words.none}
        >
          <Button onClick={() => onSearch('')} variant="secondary">
            {words.clear}
          </Button>
        </ListMessage>
      ) : (
        <ListMessage icon={<FolderIcon size={24} />} title={text.empty}>
          {addButton}
        </ListMessage>
      )
    ) : null

  const total = (typography: 'body' | 'caption') => (
    <Text color="$caption" typography={typography}>
      {text.total(forms.length)}
    </Text>
  )
  // The second width is for screens with room for the design's.
  const heads = [
    { title: text.columns.form, widths: ['auto', 'auto'] },
    {
      align: 'right' as const,
      title: text.columns.responses,
      widths: locale === 'en' ? ['112px', '112px'] : ['80px', '100px'],
    },
    { title: text.columns.state, widths: ['104px', '120px'] },
    { title: text.columns.id, widths: ['172px', '220px'] },
  ]

  return (
    <PageBody action={addButton} title={text.title}>
      <VStack gap={['12px', '16px']}>
        <ListTools
          filters={[]}
          onChange={() => onSearch('')}
          onSearch={onSearch}
          placeholder={text.search}
          search={search}
        />
        {forms.length > 0 && (
          <Flex display={['flex', 'none']} justifyContent="flex-end">
            {total('caption')}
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
          <Box aria-busy={!data} aria-label={data ? undefined : words.loading}>
            <Box
              bg="$containerBackground"
              border="solid 1px $borderLight"
              borderRadius="12px"
              display={['none', 'block']}
              overflowX="auto"
            >
              <Box
                aria-label={text.title}
                as="table"
                borderCollapse="collapse"
                minW="640px"
                selectors={{ '& tbody tr:last-child td': { borderBottom: 0 } }}
                tableLayout="fixed"
                w="100%"
              >
                <thead>
                  <Box as="tr" bg="$gray100" h="48px">
                    {heads.map((head) => (
                      <Box
                        key={head.title}
                        {...cell}
                        as="th"
                        borderColor="$border"
                        color="$text"
                        scope="col"
                        styleVars={{
                          narrow: head.widths[0],
                          wide: head.widths[1],
                        }}
                        textAlign={head.align ?? 'left'}
                        typography="body700"
                        w={['var(--narrow)', null, null, 'var(--wide)']}
                      >
                        {head.title}
                      </Box>
                    ))}
                    <Box
                      {...cell}
                      aria-label={text.actions}
                      as="th"
                      borderColor="$border"
                      scope="col"
                      w={['152px', null, null, '200px']}
                    />
                  </Box>
                </thead>
                <tbody>
                  {!data &&
                    [0, 1, 2].map((row) => (
                      <Box key={row} as="tr" h="64px">
                        <Box {...cell} as="td" colSpan={5}>
                          <Skeleton height="12px" width="320px" />
                        </Box>
                      </Box>
                    ))}
                  {forms.map((form) => (
                    <Box
                      key={form.id}
                      _hover={{ bg: '$gray100' }}
                      as="tr"
                      cursor="pointer"
                      h="64px"
                      onClick={(event: MouseEvent<HTMLElement>) => {
                        const target = event.target as Element
                        // The menu is not inside the row on the page.
                        if (
                          event.currentTarget.contains(target) &&
                          !target.closest('a,button,[role=menu]')
                        ) {
                          router.push(addressOf(form.id))
                        }
                      }}
                    >
                      <Box {...cell} as="td">
                        <VStack gap="2px">
                          {nameLink(form)}
                          {form.description && (
                            <Text
                              color="$caption"
                              overflow="hidden"
                              textOverflow="ellipsis"
                              typography="caption"
                              whiteSpace="nowrap"
                            >
                              {form.description}
                            </Text>
                          )}
                        </VStack>
                      </Box>
                      <Box
                        {...cell}
                        as="td"
                        color="$text"
                        textAlign="right"
                        typography="body"
                      >
                        {form.submissionCount.toLocaleString(locale)}
                      </Box>
                      <Box {...cell} as="td">
                        <Flex>{state(form)}</Flex>
                      </Box>
                      <Box {...cell} as="td">
                        <Flex alignItems="center" gap="4px">
                          <Text
                            bg="$gray100"
                            borderRadius="6px"
                            color="$text"
                            px="10px"
                            py="4px"
                            typography="caption600"
                          >
                            {form.id.length > ID_CHARACTERS
                              ? `${form.id.slice(0, ID_CHARACTERS)}…`
                              : form.id}
                          </Text>
                          <IconButton
                            aria-label={text.copyOf(form.name)}
                            onClick={() => void copy(form)}
                          >
                            <CopyIcon aria-hidden="true" size={20} />
                          </IconButton>
                        </Flex>
                      </Box>
                      <Box {...cell} as="td">
                        <Flex
                          alignItems="center"
                          gap="4px"
                          justifyContent="flex-end"
                        >
                          {responsesButton(form)}
                          {menu(form, 'row')}
                        </Flex>
                      </Box>
                    </Box>
                  ))}
                </tbody>
              </Box>
            </Box>

            <VStack
              as="ul"
              display={['flex', 'none']}
              gap="8px"
              listStyle="none"
              m="0"
              p="0"
            >
              {!data &&
                [0, 1, 2].map((row) => (
                  <Box key={row} as="li" h="188px">
                    <Skeleton height="100%" width="100%" />
                  </Box>
                ))}
              {forms.map((form) => (
                <Flex
                  key={form.id}
                  as="li"
                  bg="$containerBackground"
                  border="solid 1px $borderLight"
                  borderRadius="12px"
                  cursor="pointer"
                  gap="12px"
                  onClick={pressTitle}
                  p="16px"
                >
                  <VStack flex="1" gap="6px" minW="0">
                    {nameLink(form)}
                    {form.description && (
                      <Text
                        color="$caption"
                        overflowWrap="anywhere"
                        typography="caption"
                      >
                        {form.description}
                      </Text>
                    )}
                    <Text color="$caption" typography="caption">
                      {text.responses(form.submissionCount)}
                    </Text>
                    <Flex>{state(form)}</Flex>
                    <Flex pt="4px">{responsesButton(form)}</Flex>
                  </VStack>
                  {menu(form, 'card')}
                </Flex>
              ))}
            </VStack>
          </Box>
        )}
        {forms.length > 0 && (
          <Flex display={['none', 'flex']}>{total('body')}</Flex>
        )}
      </VStack>
      {deleting && (
        <DeleteForm
          busy={busy}
          form={deleting}
          onClose={() => setDeleting(null)}
          onConfirm={() => void remove()}
          text={text}
        />
      )}
    </PageBody>
  )
}
