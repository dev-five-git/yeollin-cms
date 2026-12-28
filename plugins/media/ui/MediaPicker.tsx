'use client'

import {
  Box,
  Button as Plain,
  Flex,
  Grid,
  Image,
  Input,
  Text,
  VStack,
} from '@devup-ui/react'
import { ImageIcon } from '@phosphor-icons/react/dist/ssr/Image'
import { MagnifyingGlassIcon } from '@phosphor-icons/react/dist/ssr/MagnifyingGlass'
import { useQuery, useQueryClient } from '@tanstack/react-query'
import { useDeferredValue, useRef, useState } from 'react'

import { Button } from '@/components/common/Button'
import {
  Modal,
  ModalActions,
  ModalBody,
  useCloseModal,
} from '@/components/common/Modal'
import { TextField, TextInput } from '@/components/common/TextField'
import { ListPages } from '@/components/list/ListPages'
import { useLocale } from '@/lib/locale'
import type { ImagePickerProps } from '@/lib/plugin-parts'

import {
  type MediaItem,
  mediaListKey,
  mediaQuery,
  mediaRulesQuery,
  uploadMedia,
} from './api'
import { pickerText } from './picker-text'

function CancelButton({ children }: { children: string }) {
  return (
    <Button onClick={useCloseModal()} variant="secondary">
      {children}
    </Button>
  )
}

/** Picks an image or uploads one, and may ask for its description. Figma: MD-05. */
export function MediaPicker({
  onClose,
  onlyImage = false,
  onPick,
  suggestAlt,
}: ImagePickerProps) {
  const text = pickerText(useLocale())
  const [tab, setTab] = useState<'library' | 'upload'>('library')
  const [search, setSearch] = useState('')
  const [page, setPage] = useState(1)
  const [chosen, setChosen] = useState<MediaItem | null>(null)
  const [alt, setAlt] = useState('')
  const [uploading, setUploading] = useState(false)
  const [failed, setFailed] = useState(false)
  const file = useRef<HTMLInputElement>(null)
  const queryClient = useQueryClient()
  const altRequired = useQuery(mediaRulesQuery).data?.altTextRequired ?? true
  const { data, error, refetch } = useQuery(
    mediaQuery({
      kind: 'image',
      page,
      pageSize: 12,
      search: useDeferredValue(search.trim()),
    }),
  )

  const choose = (item: MediaItem) => {
    // What was typed belongs to the image that was chosen before.
    if (item.reference !== chosen?.reference)
      setAlt(suggestAlt ? item.altText : '')
    setChosen(item)
  }

  const upload = async (image: File | undefined) => {
    if (!image) return
    setUploading(true)
    setFailed(false)
    try {
      choose(await uploadMedia(image))
      setSearch('')
      setPage(1)
      setTab('library')
      await queryClient.invalidateQueries({ queryKey: mediaListKey })
    } catch {
      setFailed(true)
    } finally {
      setUploading(false)
    }
  }

  return (
    <Modal
      medium
      onClose={onClose}
      // The image would be in the library, and not in the text.
      stays={uploading}
      title={text.insertImage}
    >
      <ModalBody>
        <Flex
          aria-label={text.source}
          borderBottom="solid 1px $border"
          gap="24px"
          role="tablist"
        >
          {(['library', 'upload'] as const).map((name) => (
            <Plain
              key={name}
              _focusVisible={{
                boxShadow: 'inset 0 0 0 2px $primary',
                outline: 'none',
              }}
              aria-selected={tab === name}
              bg="transparent"
              border="none"
              borderBottom="solid 2px"
              borderColor={tab === name ? '$primary' : 'transparent'}
              color={tab === name ? '$link' : '$caption'}
              cursor="pointer"
              h="46px"
              onClick={() => setTab(name)}
              px="4px"
              py="0"
              role="tab"
              type="button"
              typography="body600"
            >
              {name === 'library' ? text.library : text.upload}
            </Plain>
          ))}
        </Flex>

        {tab === 'upload' ? (
          <VStack
            alignItems="center"
            border="dashed 1px $border"
            borderRadius="8px"
            gap="12px"
            px="24px"
            py="48px"
          >
            <Flex color="$caption">
              <ImageIcon aria-hidden="true" size={32} />
            </Flex>
            <Button
              disabled={uploading}
              onClick={() => file.current?.click()}
              variant="secondary"
            >
              {uploading ? text.uploading : text.choose}
            </Button>
            <Text color="$caption" typography="body">
              {text.uploadHint(data?.maxUploadMegabytes ?? 5)}
            </Text>
            <Text
              color="$caption"
              textAlign="center"
              typography="body"
              wordBreak="keep-all"
            >
              {text.uploadNotice}
            </Text>
            {failed && (
              <Text color="$error" role="alert" typography="body">
                {text.uploadFailed}
              </Text>
            )}
            <Input
              ref={file}
              accept="image/*"
              aria-label={text.choose}
              display="none"
              onChange={(event) => {
                void upload(event.target.files?.[0])
                // The same file can be tried again.
                event.target.value = ''
              }}
              type="file"
            />
          </VStack>
        ) : (
          <>
            <Box w={['100%', '280px']}>
              <TextInput
                aria-label={text.search}
                onChange={(event) => {
                  setSearch(event.target.value)
                  setPage(1)
                }}
                placeholder={text.search}
                trailing={
                  <Flex color="$text" flexShrink={0} order={-1}>
                    <MagnifyingGlassIcon aria-hidden="true" size={20} />
                  </Flex>
                }
                type="search"
                value={search}
              />
            </Box>
            {error && !data ? (
              <Flex alignItems="center" gap="12px" role="alert">
                <Text color="$error" typography="body">
                  {text.failed}
                </Text>
                <Button
                  onClick={() => void refetch()}
                  size="sm"
                  variant="secondary"
                >
                  {text.retry}
                </Button>
              </Flex>
            ) : data?.total === 0 ? (
              <Text
                color="$caption"
                py="32px"
                textAlign="center"
                typography="body"
              >
                {text.noImages}
              </Text>
            ) : (
              <Grid
                aria-busy={!data}
                gap="12px"
                gridTemplateColumns={['repeat(2, 1fr)', 'repeat(4, 1fr)']}
                minH="100px"
              >
                {data?.media.map((item) => {
                  const picked = item.reference === chosen?.reference
                  return (
                    <Plain
                      key={item.id}
                      _focusVisible={{
                        boxShadow:
                          '0 0 0 2px $containerBackground, 0 0 0 4px $primary',
                        outline: 'none',
                      }}
                      aria-label={item.originalName}
                      aria-pressed={picked}
                      bg="$gray200"
                      border="solid 2px"
                      borderColor={picked ? '$primary' : 'transparent'}
                      borderRadius="8px"
                      cursor="pointer"
                      h="100px"
                      onClick={() => choose(item)}
                      overflow="hidden"
                      p="0"
                      title={item.originalName}
                      type="button"
                    >
                      <Image
                        alt=""
                        boxSize="100%"
                        loading="lazy"
                        objectFit="cover"
                        src={item.url}
                      />
                    </Plain>
                  )
                })}
              </Grid>
            )}
            {data && data.total > data.pageSize && (
              <ListPages
                onChange={setPage}
                page={page}
                pageSize={data.pageSize}
                total={data.total}
              />
            )}
          </>
        )}
        {chosen && !onlyImage && (
          <TextField
            help={text.altHelp}
            id="picked-alt"
            label={text.alt}
            onChange={(event) => setAlt(event.target.value)}
            value={alt}
            warning={altRequired || alt.trim() ? undefined : text.altMissing}
          />
        )}
      </ModalBody>
      <ModalActions>
        <CancelButton>{text.cancel}</CancelButton>
        <Button
          disabled={!chosen || (!onlyImage && altRequired && !alt.trim())}
          onClick={() =>
            chosen && onPick({ alt: alt.trim(), src: chosen.reference })
          }
        >
          {text.insert}
        </Button>
      </ModalActions>
    </Modal>
  )
}
