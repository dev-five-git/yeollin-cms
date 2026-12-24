'use client'

import { Box, Flex, Image, Text, VStack } from '@devup-ui/react'
import { useQuery } from '@tanstack/react-query'

import { Button } from '@/components/common/Button'
import { Modal, ModalActions, useCloseModal } from '@/components/common/Modal'
import { mediaUrl } from '@/components/editor/extensions'
import { mediaInfoQuery } from '@/lib/media'

import { type EditWords, type SeenEdit, useEditText } from './edit-text'
import { EditDescription } from './EditDescription'

export interface Difference {
  /** The values are references to the media library. */
  image?: boolean
  label: string
  latest: string
  mine: string
  /** The edit that `latest` comes from. */
  part: string
}

function ImageVersion({ reference }: { reference: string }) {
  const { data } = useQuery(mediaInfoQuery(reference))
  return (
    <VStack gap="8px">
      <Image
        alt=""
        borderRadius="4px"
        maxH="160px"
        objectFit="contain"
        src={mediaUrl(reference)}
        w="100%"
      />
      {data && (
        <Text color="$text" overflowWrap="anywhere" typography="caption">
          {data.originalName}
        </Text>
      )}
    </VStack>
  )
}

function Version({
  children,
  empty,
  image = false,
  label,
  latest = false,
}: {
  children: string
  /** Stands in for a field without a value. */
  empty: string
  image?: boolean
  label: string
  latest?: boolean
}) {
  return (
    <VStack flex="1" gap="4px" minW="0">
      <Text color="$caption" typography="caption">
        {label}
      </Text>
      <Box
        bg={latest ? '$gray100' : 'transparent'}
        border="solid 1px $border"
        borderRadius="8px"
        flex="1"
        px="12px"
        py="10px"
      >
        {image && children ? (
          <ImageVersion reference={children} />
        ) : (
          <Text
            color={children ? '$text' : '$caption'}
            overflowWrap="anywhere"
            typography="body"
            whiteSpace="pre-wrap"
          >
            {children || empty}
          </Text>
        )}
      </Box>
    </VStack>
  )
}

function BackButton({ children }: { children: string }) {
  return (
    <Button onClick={useCloseModal()} variant="secondary">
      {children}
    </Button>
  )
}

/** Both versions next to each other, only to copy from. Figma: 225:55736. */
export function ConflictCompare({
  differences,
  edits,
  onClose,
  onSave,
  text,
}: {
  differences: Difference[]
  edits: SeenEdit[]
  onClose: () => void
  onSave: () => void
  text: EditWords
}) {
  const { time } = useEditText()
  return (
    <Modal
      describedBy="compare-description"
      onClose={onClose}
      title={text.compareTitle}
      wide
    >
      <VStack gap="16px">
        <EditDescription id="compare-description">
          {[
            // The time and name of each one are next to its fields.
            ...(edits.length > 1
              ? [text.compareAll]
              : edits.map(({ at, by, saved }) =>
                  text.compare(by, time(at), saved),
                )),
            text.copy,
          ].join(' ')}
        </EditDescription>
        {differences.length === 0 && (
          <Text color="$caption" typography="body">
            {text.same}
          </Text>
        )}
        {differences.map(({ image, label, latest, mine, part }, index) => {
          const edit = edits.find((seen) => seen.part === part)
          return (
            // Two of them may have the same name.
            <VStack key={index} gap="8px">
              <Text color="$text" typography="body600">
                {label}
              </Text>
              <Flex flexDir={['column', 'row']} gap={['12px', '16px']}>
                <Version empty={text.empty} image={image} label={text.mine}>
                  {mine}
                </Version>
                <Version
                  empty={text.empty}
                  image={image}
                  label={
                    edit
                      ? `${text.latest} · ${edit.by} ${time(edit.at)}`
                      : text.latest
                  }
                  latest
                >
                  {latest}
                </Version>
              </Flex>
            </VStack>
          )
        })}
      </VStack>
      <ModalActions>
        <BackButton>{text.back}</BackButton>
        <Button onClick={onSave}>{text.save}</Button>
      </ModalActions>
    </Modal>
  )
}
