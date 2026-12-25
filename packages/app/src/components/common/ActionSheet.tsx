'use client'

import { BottomSheet } from '@devup-ui/components'
import { Box, Button, css, Flex, Text, VStack } from '@devup-ui/react'
import { Fragment, type ReactNode } from 'react'

import { useLocale } from '@/lib/locale'

export interface SheetAction {
  /** Takes something away for good. */
  danger?: boolean
  disabled?: boolean
  icon: ReactNode
  label: string
  /** Why nobody can choose it. */
  note?: string
  onSelect: () => void
  /** Starts a new group. */
  separated?: boolean
}

/** What an action is called, and why nobody can choose it. */
export function ActionLabel({ label, note }: { label: string; note?: string }) {
  if (!note) return <Text typography="body">{label}</Text>
  return (
    <VStack gap="2px" textAlign="left">
      <Text typography="body">{label}</Text>
      <Text color="$caption" typography="caption" wordBreak="keep-all">
        {note}
      </Text>
    </VStack>
  )
}

/** What a ⋮ button offers on mobile. Figma: 행 메뉴 (215:35715). */
export function ActionSheet({
  actions,
  label,
  large = false,
  onClose,
  open,
}: {
  actions: SheetAction[]
  /** For icons of 20px, as in the menu of forms (238:59480). */
  large?: boolean
  /** What the actions apply to. */
  label: string
  onClose: () => void
  open: boolean
}) {
  const locale = useLocale()
  return (
    <BottomSheet
      aria-label={label}
      classNames={{ content: css({ px: '8px' }) }}
      colors={{ backdrop: 'var(--overlay)' }}
      handleLabel={locale === 'en' ? 'Close' : '닫기'}
      onClose={onClose}
      open={open}
    >
      {actions.map((action) => (
        <Fragment key={action.label}>
          {action.separated && <Box bg="$borderLight" h="1px" my="4px" />}
          <Button
            _disabled={{ color: '$gray400', cursor: 'not-allowed' }}
            _focusVisible={{
              boxShadow: 'inset 0 0 0 2px $primary',
              outline: 'none',
            }}
            _hover={{ bg: '$gray100' }}
            alignItems={action.note ? 'flex-start' : 'center'}
            bg="transparent"
            border="none"
            borderRadius="8px"
            color={action.danger ? '$error' : '$title'}
            cursor="pointer"
            // The sheet moves the focus to the first of these.
            data-option=""
            disabled={action.disabled}
            display="flex"
            gap={large ? '12px' : '8px'}
            minH="48px"
            onClick={() => {
              onClose()
              action.onSelect()
            }}
            px="12px"
            py="10px"
            type="button"
            w="100%"
          >
            <Flex
              aria-hidden="true"
              color={large && !action.danger ? '$caption' : undefined}
              flexShrink={0}
            >
              {action.icon}
            </Flex>
            <ActionLabel {...action} />
          </Button>
        </Fragment>
      ))}
    </BottomSheet>
  )
}
