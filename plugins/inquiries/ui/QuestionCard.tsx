import { Flex, Text, VStack } from '@devup-ui/react'
import { FileIcon } from '@phosphor-icons/react/dist/ssr/File'
import { useState } from 'react'

import { Card } from '@/components/common/Card'
import { timeAt } from '@/lib/days'
import { fileSize } from '@/lib/file-size'
import { showToast } from '@/lib/toast'

import { downloadFile, type InquiryDetail, type StoredFile } from './api'
import type { DetailText } from './detail-text'

/** What someone has asked, as they wrote it. Figma: 10:34856. */
export function QuestionCard({
  detail: { body, createdAt, files, number },
  text,
  timeZone,
}: {
  detail: InquiryDetail
  text: DetailText
  timeZone: string
}) {
  return (
    <Card gap="12px" title={text.inquiry}>
      <Text color="$caption" typography="caption">
        {text.received(number, timeAt(createdAt, timeZone))}
      </Text>
      <Text
        color="$text"
        overflowWrap="anywhere"
        typography="body"
        whiteSpace="pre-line"
        wordBreak="keep-all"
      >
        {body}
      </Text>
      {files.length > 0 && (
        <VStack
          alignItems="flex-start"
          as="ul"
          gap={['0', '4px']}
          listStyle="none"
          m="0"
          p="0"
        >
          {files.map((file) => (
            <li key={file.id}>
              <FileButton file={file} text={text} />
            </li>
          ))}
        </VStack>
      )}
    </Card>
  )
}

function FileButton({ file, text }: { file: StoredFile; text: DetailText }) {
  const [busy, setBusy] = useState(false)
  const download = async () => {
    if (busy) return
    setBusy(true)
    try {
      await downloadFile(file)
    } catch {
      showToast(text.downloadFailed, 'error')
    }
    setBusy(false)
  }
  return (
    <Flex
      _focusVisible={{ boxShadow: '0 0 0 2px $primary', outline: 'none' }}
      _hover={{ textDecoration: 'underline' }}
      alignItems="center"
      aria-busy={busy}
      aria-label={text.download(file.name)}
      as="button"
      bg="transparent"
      border="none"
      borderRadius="4px"
      color="$text"
      cursor="pointer"
      gap="6px"
      // Fingers need more room than one line of text.
      minH={['44px', '24px']}
      onClick={() => void download()}
      p="0"
      textAlign="left"
      type="button"
    >
      <Flex color="$caption" flexShrink={0}>
        <FileIcon aria-hidden="true" size={16} />
      </Flex>
      <Text overflowWrap="anywhere" typography="body">
        {file.name} · {fileSize(file.sizeBytes)}
      </Text>
    </Flex>
  )
}
