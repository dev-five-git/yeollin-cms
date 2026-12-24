'use client'

import { ProgressBar } from '@devup-ui/components'
import { Box, css, Flex, Input, Text, VStack } from '@devup-ui/react'
import { DownloadSimpleIcon } from '@phosphor-icons/react/dist/ssr/DownloadSimple'
import { FileIcon } from '@phosphor-icons/react/dist/ssr/File'
import { PlusIcon } from '@phosphor-icons/react/dist/ssr/Plus'
import { XIcon } from '@phosphor-icons/react/dist/ssr/X'
import { type ReactNode, useEffect, useRef } from 'react'

import { Button } from '@/components/common/Button'
import { FieldError } from '@/components/common/Field'
import { IconButton } from '@/components/common/IconButton'
import type { OwnTools } from '@/components/content/own-editor'
import { useFileDrop } from '@/components/files/use-file-drop'
import { useUploads } from '@/components/files/use-uploads'
import { fileSize } from '@/lib/file-size'
import { ACCEPTED } from '@/lib/files'
import { showToast } from '@/lib/toast'

import type { Board } from './api'
import {
  type Attachment,
  ATTACHMENTS_API,
  attachmentsOf,
  downloadAttachment,
} from './posts-api'
import type { PostsText } from './posts-text'

/** Of one post. The server refuses more. */
export const MOST_FILES = 10

function Row({
  children,
  name,
  state,
}: {
  children: ReactNode
  name: string
  /** Goes below the name where both have no room. */
  state: ReactNode
}) {
  return (
    <Flex
      alignItems="center"
      as="li"
      bg="$gray100"
      borderRadius="8px"
      gap="8px"
      px="12px"
      py="8px"
    >
      <Flex color="$caption" flexShrink={0}>
        <FileIcon aria-hidden="true" size={20} />
      </Flex>
      <Flex
        alignItems="center"
        columnGap="8px"
        flex="1"
        flexWrap="wrap"
        minW="0"
      >
        <Text
          color="$text"
          flex="1 1 72px"
          minW="0"
          overflowWrap="anywhere"
          typography="body"
          wordBreak="keep-all"
        >
          {name}
        </Text>
        <Flex
          alignItems="center"
          color="$caption"
          flexShrink={0}
          gap="8px"
          typography="caption"
        >
          {state}
        </Flex>
      </Flex>
      {children}
    </Flex>
  )
}

/** Files that visitors download from a post. Figma: 260:77611, 260:77714. */
export function Attachments({
  board,
  change,
  errors,
  locked,
  text: { attachments: text },
  values,
  wait,
}: OwnTools & { board: Board; text: PostsText }) {
  const files = attachmentsOf(values)
  const input = useRef<HTMLInputElement>(null)
  const list = useRef<HTMLUListElement>(null)
  const addButton = useRef<HTMLDivElement>(null)
  const enabled = board.attachmentsEnabled
  const megabytes = board.attachmentMaxMb

  const { add, cancel, uploads } = useUploads<Attachment>({
    limits: { document: megabytes, image: megabytes },
    onSent: (file) =>
      change((current) => ({
        attachments: [...attachmentsOf(current), file],
      })),
    path: `${ATTACHMENTS_API}?board=${board.id}`,
    room: MOST_FILES - files.length,
    words: text,
  })
  const room = MOST_FILES - files.length - uploads.length
  const dragging = useFileDrop(enabled && !locked ? add : undefined)

  const uploading = uploads.length > 0
  useEffect(() => {
    wait(uploading)
    return () => wait(false)
  }, [uploading, wait])

  /** What people press next, as the button that they have pressed is gone. */
  const focusNear = (index: number) =>
    requestAnimationFrame(() => {
      const left = list.current?.querySelectorAll<HTMLElement>('[data-remove]')
      const next = left?.[Math.min(index, left.length - 1)]
      ;(next ?? addButton.current?.querySelector('button'))?.focus()
    })
  const remove = (index: number) => {
    change({ attachments: files.filter((_, other) => other !== index) })
    focusNear(index)
  }

  if (!enabled && files.length === 0) return null
  return (
    <VStack gap="8px" id="content-attachments">
      <Flex alignItems="center" gap="4px" id="content-attachments-label">
        <Text color="$title" typography="body600">
          {text.title}
        </Text>
        <Text color="$caption" typography="body">
          {text.optional}
        </Text>
      </Flex>
      {enabled && (
        <Text color="$caption" typography="caption" wordBreak="keep-all">
          {text.help(megabytes, MOST_FILES)}
        </Text>
      )}
      {(files.length > 0 || uploading) && (
        <VStack
          ref={list}
          aria-labelledby="content-attachments-label"
          as="ul"
          gap="8px"
          listStyle="none"
          m="0"
          p="0"
        >
          {files.map((file, index) => (
            <Row
              key={file.id}
              name={file.name}
              state={fileSize(file.sizeBytes)}
            >
              <IconButton
                aria-label={text.download(file.name)}
                onClick={() => {
                  downloadAttachment(file).catch(() =>
                    showToast(text.downloadFailed, 'error'),
                  )
                }}
              >
                <DownloadSimpleIcon aria-hidden="true" size={20} />
              </IconButton>
              <IconButton
                aria-label={text.remove(file.name)}
                data-remove=""
                disabled={locked}
                onClick={() => remove(index)}
              >
                <XIcon aria-hidden="true" size={20} />
              </IconButton>
            </Row>
          ))}
          {uploads.map(({ file, id, progress }, index) => {
            const state =
              progress === null ? text.waiting : text.uploading(progress)
            return (
              <Row
                key={`upload-${id}`}
                name={file.name}
                state={
                  <>
                    <Box w={['56px', '120px']}>
                      <ProgressBar
                        aria-label={file.name}
                        aria-valuetext={state}
                        classNames={{
                          track: css({ borderRadius: '3px', h: '6px' }),
                        }}
                        colors={{ track: 'var(--gray200)' }}
                        // Not green once everything is sent, as the server still has to answer.
                        status="progress"
                        value={progress ?? 0}
                      />
                    </Box>
                    {state}
                  </>
                }
              >
                <IconButton
                  aria-label={text.cancel(file.name)}
                  data-remove=""
                  onClick={() => {
                    cancel(id)
                    focusNear(files.length + index)
                  }}
                >
                  <XIcon aria-hidden="true" size={20} />
                </IconButton>
              </Row>
            )
          })}
        </VStack>
      )}
      {enabled && (
        <Flex ref={addButton}>
          <Input
            ref={input}
            accept={ACCEPTED}
            aria-label={text.add}
            display="none"
            multiple
            onChange={(event) => {
              add([...(event.target.files ?? [])])
              // The same file can be tried again.
              event.target.value = ''
            }}
            type="file"
          />
          {dragging ? (
            <Flex
              alignItems="center"
              bg="$primaryBg"
              border="dashed 1px $primary"
              borderRadius="8px"
              color="$link"
              h={['44px', '32px']}
              justifyContent="center"
              typography="caption600"
              w="100%"
            >
              {text.drop}
            </Flex>
          ) : (
            <Button
              disabled={locked || room <= 0}
              icon={
                <Flex color={locked ? '$gray400' : '$caption'}>
                  <PlusIcon aria-hidden="true" size={16} />
                </Flex>
              }
              onClick={() => input.current?.click()}
              size="sm"
              variant="secondary"
            >
              {text.add}
            </Button>
          )}
        </Flex>
      )}
      {errors.attachments && (
        <FieldError id="content-attachments">{errors.attachments}</FieldError>
      )}
    </VStack>
  )
}
