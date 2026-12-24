'use client'

import { Box, Center, Flex, Grid, Input, Text, VStack } from '@devup-ui/react'
import { ArrowCounterClockwiseIcon } from '@phosphor-icons/react/dist/ssr/ArrowCounterClockwise'
import { CloudArrowUpIcon } from '@phosphor-icons/react/dist/ssr/CloudArrowUp'
import { FolderIcon } from '@phosphor-icons/react/dist/ssr/Folder'
import { MagnifyingGlassIcon } from '@phosphor-icons/react/dist/ssr/MagnifyingGlass'
import { UploadSimpleIcon } from '@phosphor-icons/react/dist/ssr/UploadSimple'
import { WifiSlashIcon } from '@phosphor-icons/react/dist/ssr/WifiSlash'
import { useQuery, useQueryClient } from '@tanstack/react-query'
import { usePathname, useRouter, useSearchParams } from 'next/navigation'
import { Suspense, useEffect, useRef, useState } from 'react'

import { Button } from '@/components/common/Button'
import { LeaveDialog } from '@/components/common/LeaveDialog'
import { LeaveGuard } from '@/components/common/LeaveGuard'
import { Skeleton } from '@/components/common/Skeleton'
import { PageBody } from '@/components/layout/PageBody'
import { listText } from '@/components/list/list-text'
import { ListMessage } from '@/components/list/ListMessage'
import { ListPages } from '@/components/list/ListPages'
import { ListTools } from '@/components/list/ListTools'
import { dashboardQuery } from '@/lib/dashboard'
import { useLocale } from '@/lib/locale'
import {
  ACCEPTED,
  fileSize,
  mediaInfoQuery,
  type MediaKind,
  mediaListKey,
  mediaQuery,
} from '@/lib/media'
import type { Menu } from '@/lib/menu'

import { mediaText } from './media-text'
import { MediaCard, UploadCard } from './MediaCard'
import { MediaDetail } from './MediaDetail'
import { useUploads } from './use-uploads'
import { collectionLabels } from './uses'

/** Fills whole rows of two, three, four, and six cards. */
const PAGE_SIZE = 24

const KINDS = ['image', 'document'] as const satisfies MediaKind[]

interface Address {
  /** Id of the file whose details are open. */
  file: string
  kind: MediaKind | ''
  page: number
  search: string
}

/** The conditions and the open file, so they survive a reload and a return. */
function useAddress() {
  const router = useRouter()
  const pathname = usePathname()
  const params = useSearchParams()
  const address: Address = {
    file: params.get('file') ?? '',
    kind: KINDS.find((kind) => kind === params.get('kind')) ?? '',
    page: Math.max(1, Math.trunc(Number(params.get('page'))) || 1),
    search: params.get('search') ?? '',
  }

  /** Other conditions start at the first page again, without an open file. */
  const change = (
    changes: Partial<Address>,
    how: 'push' | 'replace' = 'replace',
  ) => {
    const next = { ...address, file: '', page: 1, ...changes }
    const query = new URLSearchParams()
    if (next.search) query.set('search', next.search)
    if (next.kind) query.set('kind', next.kind)
    if (next.page > 1) query.set('page', String(next.page))
    if (next.file) query.set('file', next.file)
    router[how](query.size ? `${pathname}?${query}` : pathname)
  }

  return { address, change }
}

/** Takes files that are dropped anywhere on the page. */
function useFileDrop(onDrop: (files: File[]) => void) {
  const [dragging, setDragging] = useState(false)
  useEffect(() => {
    const carries = (event: DragEvent) =>
      event.dataTransfer?.types.includes('Files') &&
      !document.querySelector('dialog[open]')
    const over = (event: DragEvent) => {
      if (!carries(event)) return
      event.preventDefault()
      setDragging(true)
    }
    const leave = (event: DragEvent) => {
      // Null once the pointer is outside the window.
      if (!event.relatedTarget) setDragging(false)
    }
    const drop = (event: DragEvent) => {
      if (!carries(event)) return
      event.preventDefault()
      setDragging(false)
      onDrop([...(event.dataTransfer?.files ?? [])])
    }
    window.addEventListener('dragover', over)
    window.addEventListener('dragleave', leave)
    window.addEventListener('drop', drop)
    return () => {
      window.removeEventListener('dragover', over)
      window.removeEventListener('dragleave', leave)
      window.removeEventListener('drop', drop)
    }
  }, [onDrop])
  return dragging
}

/** Images and documents for content. Figma: CT-13 (10:13349). */
export function MediaLibrary({ menu }: { menu: Menu }) {
  return (
    <Suspense>
      <Library menu={menu} />
    </Suspense>
  )
}

function Library({ menu }: { menu: Menu }) {
  const locale = useLocale()
  const text = mediaText(locale)
  const words = listText(locale)
  const router = useRouter()
  const queryClient = useQueryClient()
  const { address, change } = useAddress()
  const { file, kind, page, search } = address
  const input = useRef<HTMLInputElement>(null)
  /** Whether going back closes the details, as they were opened from here. */
  const opened = useRef(false)
  const shown = useRef('')
  const [alt, setAlt] = useState<string | null>(null)
  const [leaving, setLeaving] = useState<(() => void) | null>(null)

  const { data, error, isPlaceholderData, refetch } = useQuery(
    mediaQuery({ kind, page, pageSize: PAGE_SIZE, search }),
  )
  const media = data?.media ?? []
  const total = data?.total ?? 0
  const limit = data?.maxUploadMegabytes ?? 5
  const { add, cancel, uploads } = useUploads(limit, text)
  const dragging = useFileDrop(add)

  // Uploads and other conditions can move the open file to another page.
  const listed = media.find(({ id }) => id === file)
  const info = useQuery({
    ...mediaInfoQuery(`media:${file}`),
    enabled: Boolean(file) && Boolean(data) && !listed,
  })
  const selected = file ? (listed ?? info.data) : undefined
  const dirty =
    selected !== undefined && alt !== null && alt.trim() !== selected.altText

  const lastPage = Math.max(1, Math.ceil(total / PAGE_SIZE))
  const outside = Boolean(data) && !isPlaceholderData && page > lastPage
  const gone = Boolean(file) && !listed && info.isError
  useEffect(() => {
    if (outside) change({ page: lastPage })
    else if (gone) change({ page })
  })

  // On mobile the details take the place of the list, so the focus follows.
  useEffect(() => {
    if (!file && shown.current)
      document.getElementById(`media-${shown.current}`)?.focus()
    shown.current = file
  }, [file])

  const guard = dirty ? 'text' : uploads.length > 0 ? 'files' : null
  // The guard adds a step to the history, so one step back is not enough.
  useEffect(() => {
    if (guard) opened.current = false
  }, [guard])

  /** Asks first if a description would be lost. */
  const leave = (action: () => void) => {
    const go = () => {
      setAlt(null)
      setLeaving(null)
      action()
    }
    if (dirty) setLeaving(() => go)
    else go()
  }
  const close = () =>
    leave(() => {
      if (opened.current) router.back()
      else change({ page })
      opened.current = false
    })
  const press = (id: string) => {
    if (id === file) return close()
    leave(() => {
      if (!file) opened.current = true
      change({ file: id, page }, file ? 'replace' : 'push')
    })
  }

  const uploadButton = (
    <Button
      icon={<UploadSimpleIcon aria-hidden="true" size={20} />}
      onClick={() => input.current?.click()}
    >
      {text.upload}
    </Button>
  )
  const summary =
    data && text.total(total, total ? fileSize(data.totalBytes) : '')
  const labels = collectionLabels(menu)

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
    ) : data && total === 0 && !isPlaceholderData && uploads.length === 0 ? (
      search || kind ? (
        <ListMessage
          icon={<MagnifyingGlassIcon size={24} />}
          title={words.none}
        >
          <Button
            onClick={() => change({ kind: '', search: '' })}
            variant="secondary"
          >
            {words.clear}
          </Button>
        </ListMessage>
      ) : (
        <Box pb="48px">
          <ListMessage icon={<FolderIcon size={24} />} title={text.empty}>
            {uploadButton}
          </ListMessage>
          <Text
            as="p"
            color="$caption"
            m="0"
            px="24px"
            textAlign="center"
            typography="caption"
            wordBreak="keep-all"
          >
            <Box as="span" display={['none', 'block']}>
              {text.dropHint}
            </Box>
            <Box as="span" display={['block', 'inline']}>
              {text.formats.image}
            </Box>
            <Box as="span" display={['none', 'inline']}>
              {', '}
            </Box>
            <Box as="span" display={['block', 'inline']}>
              {text.formats.document}
            </Box>
            <Box as="span" display="block">
              {text.limit(limit)}
            </Box>
          </Text>
        </Box>
      )
    ) : null

  return (
    <PageBody
      action={uploadButton}
      item={selected && { onBack: close }}
      title={text.title}
    >
      <Input
        ref={input}
        accept={ACCEPTED}
        aria-label={text.upload}
        display="none"
        multiple
        onChange={(event) => {
          add([...(event.target.files ?? [])])
          // The same file can be tried again.
          event.target.value = ''
        }}
        type="file"
      />
      <VStack gap={['12px', '16px']}>
        <VStack
          display={[selected ? 'none' : 'flex', 'flex']}
          gap={['12px', '16px']}
        >
          <ListTools
            filters={[
              {
                id: 'kind',
                label: text.kind,
                options: [
                  { label: text.allKinds, value: '' },
                  ...KINDS.map((value) => ({
                    label: text.kinds[value],
                    value,
                  })),
                ],
                value: kind,
              },
            ]}
            onChange={(values) => leave(() => change(values))}
            onSearch={(value) => leave(() => change({ search: value }))}
            placeholder={text.search}
            search={search}
          >
            <Text color="$caption" typography="body" whiteSpace="nowrap">
              {summary}
            </Text>
          </ListTools>
        </VStack>
        <Grid
          alignItems="flex-start"
          columnGap="24px"
          gridTemplateColumns={[
            'minmax(0, 1fr)',
            null,
            selected ? 'minmax(0, 1fr) 360px' : 'minmax(0, 1fr)',
          ]}
        >
          <Box
            display={[selected ? 'none' : 'block', 'block']}
            gridColumn="1"
            gridRow="1"
            minH={dragging ? '420px' : '0'}
            pos="relative"
          >
            {message ? (
              <Box
                bg="$containerBackground"
                border="solid 1px $borderLight"
                borderRadius="12px"
              >
                {message}
              </Box>
            ) : (
              <Grid
                aria-busy={!data || isPlaceholderData}
                aria-label={data ? text.title : words.loading}
                as="ul"
                gap="16px"
                gridTemplateColumns={[
                  'repeat(auto-fill, minmax(136px, 1fr))',
                  'repeat(auto-fill, 172px)',
                  // Two columns are left at 1024 pixels.
                  selected
                    ? 'repeat(auto-fill, minmax(150px, 1fr))'
                    : 'repeat(auto-fill, 172px)',
                ]}
                listStyle="none"
                m="0"
                opacity={isPlaceholderData ? 0.6 : 1}
                p="0"
              >
                {uploads.map((upload) => (
                  <li key={upload.id}>
                    <UploadCard
                      onCancel={() => cancel(upload.id)}
                      text={text}
                      upload={upload}
                    />
                  </li>
                ))}
                {!data &&
                  [0, 1, 2, 3].map((card) => (
                    <VStack
                      key={card}
                      as="li"
                      bg="$containerBackground"
                      border="solid 1px $borderLight"
                      borderRadius="12px"
                      gap="8px"
                      p="8px"
                    >
                      <Skeleton height="120px" width="100%" />
                      <VStack
                        gap="8px"
                        h="46px"
                        justifyContent="center"
                        p="4px"
                      >
                        <Skeleton height="12px" width="100%" />
                        <Skeleton height="12px" width="64px" />
                      </VStack>
                    </VStack>
                  ))}
                {media.map((item) => (
                  <li key={item.id}>
                    <MediaCard
                      item={item}
                      onPress={() => press(item.id)}
                      selected={item.id === file}
                    />
                  </li>
                ))}
              </Grid>
            )}
            {dragging && (
              <Center
                bg="$primaryBg"
                border="dashed 2px $primary"
                borderRadius="12px"
                flexDir="column"
                gap="12px"
                h="420px"
                left="0"
                p="24px"
                // Leaving it is leaving the page, not entering a card.
                pointerEvents="none"
                pos="absolute"
                textAlign="center"
                top="0"
                w="100%"
                zIndex={2}
              >
                <Flex color="$link">
                  <CloudArrowUpIcon aria-hidden="true" size={40} />
                </Flex>
                <Text color="$link" typography="bodyLg600">
                  {text.drop}
                </Text>
                <Text color="$text" typography="caption" wordBreak="keep-all">
                  {text.formats.image}, {text.formats.document} ·{' '}
                  {text.limit(limit)}
                </Text>
              </Center>
            )}
          </Box>
          {selected && (
            <Box
              borderRadius="12px"
              boxShadow={['none', '0 12px 32px $shadow', 'none']}
              gridColumn={['1', null, '2']}
              gridRow="1"
              justifySelf={['stretch', 'end']}
              maxH={['none', 'calc(100dvh - 112px)']}
              overflowY={['visible', 'auto']}
              pos={['static', 'sticky']}
              top="24px"
              w={['100%', '360px']}
              zIndex={1}
            >
              <MediaDetail
                key={selected.id}
                alt={alt}
                item={selected}
                labels={labels}
                onAlt={setAlt}
                onClose={close}
                onDeleted={() => {
                  setAlt(null)
                  opened.current = false
                  queryClient.removeQueries({
                    queryKey: dashboardQuery.queryKey,
                    type: 'inactive',
                  })
                  void queryClient.invalidateQueries({ queryKey: mediaListKey })
                  change({ page })
                }}
                text={text}
              />
            </Box>
          )}
        </Grid>
        <Box display={[selected ? 'none' : 'block', 'block']}>
          {total > PAGE_SIZE && (
            <ListPages
              hideTotal
              onChange={(next) => leave(() => change({ page: next }))}
              page={page}
              pageSize={PAGE_SIZE}
              total={total}
            />
          )}
        </Box>
      </VStack>
      {guard && (
        <LeaveGuard
          key={guard}
          text={guard === 'files' ? text.leaving : undefined}
        />
      )}
      {leaving && (
        <LeaveDialog onLeave={leaving} onStay={() => setLeaving(null)} />
      )}
    </PageBody>
  )
}
