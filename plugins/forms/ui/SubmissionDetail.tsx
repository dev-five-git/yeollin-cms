'use client'

import { Box, Flex, Text, VStack } from '@devup-ui/react'
import { ArrowCounterClockwiseIcon } from '@phosphor-icons/react/dist/ssr/ArrowCounterClockwise'
import { FileIcon } from '@phosphor-icons/react/dist/ssr/File'
import { TrashIcon } from '@phosphor-icons/react/dist/ssr/Trash'
import { WifiSlashIcon } from '@phosphor-icons/react/dist/ssr/WifiSlash'
import { XIcon } from '@phosphor-icons/react/dist/ssr/X'
import { useQuery } from '@tanstack/react-query'
import { type ReactNode, useEffect, useState } from 'react'

import { Button } from '@/components/common/Button'
import { IconButton } from '@/components/common/IconButton'
import {
  Modal,
  ModalActions,
  ModalBody,
  useCloseModal,
} from '@/components/common/Modal'
import { Skeleton } from '@/components/common/Skeleton'
import { listText } from '@/components/list/list-text'
import { ListMessage } from '@/components/list/ListMessage'
import { timeAt } from '@/lib/days'
import { fileSize } from '@/lib/file-size'
import { useLocale } from '@/lib/locale'
import { showToast } from '@/lib/toast'

import {
  deleteSubmission,
  downloadSubmissionFile,
  FormRequestError,
  type Submission,
  type SubmissionFile,
  submissionQuery,
} from './api'
import { answerText, type InboxText } from './inbox-text'

/** A whole response. Figma: EN-05 (10:15399 and 124:193944). */
export function SubmissionDetail({
  id,
  onClose,
  onGone,
  text,
  timeZone,
  withForm,
}: {
  id: string
  onClose: () => void
  /** The response is no longer there. */
  onGone: () => void
  text: InboxText
  timeZone: string
  /** Name the form, as the list has responses of all. */
  withForm: boolean
}) {
  const words = listText(useLocale())
  const { data, error, refetch } = useQuery(submissionQuery(id))
  const [asking, setAsking] = useState(false)
  const [busy, setBusy] = useState(false)

  const gone = error instanceof FormRequestError && error.status === 404
  useEffect(() => {
    if (gone) onGone()
  })

  const remove = async () => {
    setAsking(false)
    setBusy(true)
    try {
      await deleteSubmission(id)
      onGone()
      showToast(text.deleted)
    } catch {
      setBusy(false)
      showToast(text.deleteFailed, 'error')
    }
  }

  const closeButton = (
    <Box display={['none', 'block']}>
      <IconButton aria-label={text.close} onClick={onClose}>
        <XIcon aria-hidden="true" size={20} />
      </IconButton>
    </Box>
  )

  return (
    <VStack
      aria-busy={!data && !error}
      aria-label={data ? undefined : text.title}
      aria-labelledby={data && 'submission-name'}
      as="section"
      bg="$containerBackground"
      border="solid 1px $borderLight"
      borderRadius="12px"
      gap="16px"
      p={['16px', '24px']}
    >
      {data ? (
        <>
          <Flex alignItems="center" gap="12px">
            <Text
              as="h2"
              color="$title"
              flex="1"
              id="submission-name"
              m="0"
              typography="h3"
            >
              {text.response(data.number)}
            </Text>
            <Flex gap="4px">
              <IconButton
                aria-label={text.delete}
                disabled={busy}
                onClick={() => setAsking(true)}
                outlined
              >
                <TrashIcon aria-hidden="true" size={20} />
              </IconButton>
              {closeButton}
            </Flex>
          </Flex>
          <Text color="$caption" overflowWrap="anywhere" typography="caption">
            {withForm
              ? text.ofForm(data.formName, timeAt(data.createdAt, timeZone))
              : text.sentAt(timeAt(data.createdAt, timeZone))}
          </Text>
          <Answers submission={data} text={text} />
        </>
      ) : error ? (
        <>
          <Flex justifyContent="flex-end">{closeButton}</Flex>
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
              {words.retry}
            </Button>
          </ListMessage>
        </>
      ) : (
        <>
          <Flex h={['44px', '38px']} justifyContent="space-between">
            <Skeleton height="20px" width="120px" />
            {closeButton}
          </Flex>
          {[0, 1, 2, 3].map((row) => (
            <VStack key={row} gap="8px" py="12px">
              <Skeleton height="12px" width="64px" />
              <Skeleton height="16px" width="200px" />
            </VStack>
          ))}
        </>
      )}
      {asking && data && (
        <Modal
          describedBy="delete-submission"
          onClose={() => setAsking(false)}
          role="alertdialog"
          title={text.deleteTitle}
        >
          <ModalBody id="delete-submission">
            <Text
              bg="$gray100"
              borderRadius="8px"
              color="$title"
              overflowWrap="anywhere"
              px="16px"
              py="12px"
              typography="body600"
            >
              {text.response(data.number)} · {data.formName}
            </Text>
            <Text color="$text" typography="body" wordBreak="keep-all">
              {text.deleteNote}
            </Text>
            <Text color="$caption" typography="caption" wordBreak="keep-all">
              {text.undone}
            </Text>
          </ModalBody>
          <DeleteActions onDelete={() => void remove()} text={text} />
        </Modal>
      )}
    </VStack>
  )
}

function DeleteActions({
  onDelete,
  text,
}: {
  onDelete: () => void
  text: InboxText
}) {
  return (
    <ModalActions>
      <Button onClick={useCloseModal()} variant="secondary">
        {text.cancel}
      </Button>
      <Button onClick={onDelete} variant="danger">
        {text.delete}
      </Button>
    </ModalActions>
  )
}

function Answers({
  submission: { fields, files, values },
  text,
}: {
  submission: Submission
  text: InboxText
}) {
  return (
    <VStack as="dl" gap="16px" m="0">
      {fields.map(({ details, id, kind, label }) => {
        const own = files.filter(({ fieldId }) => fieldId === id)
        return (
          <VStack
            key={id}
            borderTop="solid 1px $borderLight"
            gap="4px"
            py="12px"
          >
            <Text
              as="dt"
              color="$caption"
              overflowWrap="anywhere"
              typography="caption600"
              wordBreak="keep-all"
            >
              {label}
            </Text>
            {own.length > 0 ? (
              <VStack alignItems="flex-start" as="dd" gap="4px" m="0">
                {own.map((file) => (
                  <FileButton key={file.id} file={file} text={text} />
                ))}
              </VStack>
            ) : (
              <Box as="dd" m="0">
                <Value>{answerText(kind, values[id], text) || '-'}</Value>
                {kind === 'consent' && details && (
                  <Shown details={details} id={id} text={text} />
                )}
              </Box>
            )}
          </VStack>
        )
      })}
    </VStack>
  )
}

const Value = ({ children }: { children: ReactNode }) => (
  <Text
    as="div"
    color="$text"
    overflowWrap="anywhere"
    typography="body"
    whiteSpace="pre-line"
    wordBreak="keep-all"
  >
    {children}
  </Text>
)

/** The full text that someone saw when they agreed or did not. */
function Shown({
  details,
  id,
  text,
}: {
  details: string
  id: string
  text: InboxText
}) {
  const [open, setOpen] = useState(false)
  return (
    <VStack alignItems="flex-start" gap="8px" pt="4px">
      <Button
        aria-controls={`shown-${id}`}
        aria-expanded={open}
        onClick={() => setOpen(!open)}
        size="sm"
        variant="secondary"
      >
        {open ? text.hideDetails : text.showDetails}
      </Button>
      <Box display={open ? 'block' : 'none'} id={`shown-${id}`}>
        <Value>{details}</Value>
      </Box>
    </VStack>
  )
}

function FileButton({ file, text }: { file: SubmissionFile; text: InboxText }) {
  const [busy, setBusy] = useState(false)
  const download = async () => {
    if (busy) return
    setBusy(true)
    try {
      await downloadSubmissionFile(file)
    } catch {
      showToast(text.fileFailed, 'error')
    }
    setBusy(false)
  }
  return (
    <Flex
      _focusVisible={{ boxShadow: '0 0 0 2px $primary', outline: 'none' }}
      _hover={{ textDecoration: 'underline' }}
      alignItems="center"
      aria-busy={busy}
      aria-label={text.file(file.name)}
      as="button"
      bg="transparent"
      border="none"
      borderRadius="4px"
      color="$link"
      cursor="pointer"
      gap="8px"
      // Fingers need more room than one line of text.
      minH={['44px', '24px']}
      onClick={() => void download()}
      p="0"
      textAlign="left"
      type="button"
    >
      <Flex color="$caption" flexShrink={0}>
        <FileIcon aria-hidden="true" size={20} />
      </Flex>
      <Text overflowWrap="anywhere" typography="body">
        {file.name} · {fileSize(file.sizeBytes)}
      </Text>
    </Flex>
  )
}
