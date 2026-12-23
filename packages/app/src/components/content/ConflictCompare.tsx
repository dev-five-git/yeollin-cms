'use client'

import { Box, Flex, Text, VStack } from '@devup-ui/react'

import { Button } from '@/components/common/Button'
import { Modal, ModalActions, useCloseModal } from '@/components/common/Modal'
import { type ContentConflict, languageName } from '@/lib/content-edit'

import { useEditText, who } from './edit-text'
import { EditDescription } from './EditDescription'

export interface Difference {
  label: string
  latest: string
  mine: string
  part: ContentConflict['part']
}

function Version({
  children,
  empty,
  label,
  latest = false,
}: {
  children: string
  /** Stands in for a field without a value. */
  empty: string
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
        <Text
          color={children ? '$text' : '$caption'}
          overflowWrap="anywhere"
          typography="body"
          whiteSpace="pre-wrap"
        >
          {children || empty}
        </Text>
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
  conflicts,
  differences,
  language,
  onClose,
  onSave,
}: {
  conflicts: ContentConflict[]
  differences: Difference[]
  language: string
  onClose: () => void
  onSave: () => void
}) {
  const { locale, text, time } = useEditText()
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
            ...conflicts.map((conflict) =>
              text.compare(
                who(conflict),
                time(conflict.edit.editedAt ?? ''),
                text.savedPart[conflict.part](languageName(language, locale)),
              ),
            ),
            text.copy,
          ].join(' ')}
        </EditDescription>
        {differences.length === 0 && (
          <Text color="$caption" typography="body">
            {text.same}
          </Text>
        )}
        {differences.map(({ label, latest, mine, part }) => {
          const edit = conflicts.find((conflict) => conflict.part === part)
          return (
            <VStack key={label} gap="8px">
              <Text color="$text" typography="body600">
                {label}
              </Text>
              <Flex flexDir={['column', 'row']} gap={['8px', '16px']}>
                <Version empty={text.empty} label={text.mine}>
                  {mine}
                </Version>
                <Version
                  empty={text.empty}
                  label={
                    edit
                      ? `${text.latest} · ${who(edit)} ${time(edit.edit.editedAt ?? '')}`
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
