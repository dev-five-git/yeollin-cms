'use client'

import { Checkbox } from '@devup-ui/components'
import { Box, Button, Flex, Text, VStack } from '@devup-ui/react'
import { CaretRightIcon } from '@phosphor-icons/react/dist/ssr/CaretRight'

import { Badge, TintedGround } from '@/components/common/Badge'
import { Skeleton } from '@/components/common/Skeleton'

import type { ApprovalsText } from './approvals-text'
import type { Review } from './reviews-api'

/** One card for each request. Figma: 10:32686, 118:45714, 19:52265. */
export function ApprovalList({
  detailOf,
  mine,
  onOpen,
  onSelect,
  open,
  reviews,
  selected,
  text,
}: {
  /** Where it is, who has asked, and when. */
  detailOf: (review: Review) => string
  /** Whether the person who looks at it has asked. */
  mine: (review: Review) => boolean
  onOpen: (review: Review) => void
  onSelect: (review: Review, on: boolean) => void
  /** ID of the one that is shown next to the list. */
  open?: string
  /** Left out until they are known. */
  reviews?: Review[]
  selected: string[]
  text: ApprovalsText
}) {
  return (
    <VStack as="ul" gap="8px" listStyle="none" m="0" p="0">
      {!reviews &&
        [0, 1, 2].map((row) => (
          <VStack
            key={row}
            as="li"
            bg="$containerBackground"
            border="solid 1px $borderLight"
            borderRadius="12px"
            gap="12px"
            h="84px"
            justifyContent="center"
            px="16px"
          >
            <Skeleton height="12px" width="180px" />
            <Skeleton height="12px" width="140px" />
          </VStack>
        ))}
      {reviews?.map((review) => {
        const chosen = selected.includes(review.id)
        const shown = review.id === open
        const waiting = review.review.state === 'requested'
        return (
          <Flex
            key={review.id}
            _hover={{ borderColor: shown ? undefined : '$border' }}
            as="li"
            bg={chosen ? '$primaryBg' : '$containerBackground'}
            border="solid 1px"
            borderColor={['$borderLight', shown ? '$primary' : '$borderLight']}
            borderRadius="12px"
            // Thicker without moving what is inside.
            boxShadow={['none', shown ? 'inset 0 0 0 1px $primary' : 'none']}
            gap="12px"
            p="16px"
            pos="relative"
          >
            {waiting && (
              <Flex alignItems="center" h="24px" pos="relative" zIndex={1}>
                <Checkbox
                  aria-label={text.select(review.title)}
                  checked={chosen}
                  disabled={mine(review)}
                  onChange={(on) => onSelect(review, on)}
                />
              </Flex>
            )}
            <VStack flex="1" gap="8px" minW="0">
              <Flex gap="8px">
                <Button
                  _after={{
                    borderRadius: '12px',
                    content: '""',
                    inset: '0',
                    pos: 'absolute',
                  }}
                  _focusVisible={{ outline: 'none' }}
                  aria-current={shown ? 'true' : undefined}
                  bg="transparent"
                  border="none"
                  color="$title"
                  cursor="pointer"
                  display="-webkit-box"
                  flex="1"
                  id={`approval-${review.id}`}
                  minW="0"
                  onClick={() => onOpen(review)}
                  overflow="hidden"
                  overflowWrap="anywhere"
                  p="0"
                  selectors={{
                    '&:focus-visible::after': {
                      boxShadow: '0 0 0 2px $primary',
                    },
                  }}
                  textAlign="left"
                  title={review.title}
                  type="button"
                  typography="body600"
                  WebkitBoxOrient="vertical"
                  WebkitLineClamp="2"
                  wordBreak="keep-all"
                >
                  {review.title}
                </Button>
                <TintedGround tinted={chosen}>
                  {waiting ? (
                    <Badge
                      tone={review.kind === 'edit' ? 'warning' : 'primary'}
                    >
                      {text.kinds[review.kind]}
                    </Badge>
                  ) : (
                    <Badge tone="error">{text.states.rejected}</Badge>
                  )}
                </TintedGround>
              </Flex>
              <Text
                color="$caption"
                overflowWrap="anywhere"
                typography="caption"
                wordBreak="keep-all"
              >
                {detailOf(review)}
              </Text>
            </VStack>
            <Box alignSelf="center" color="$text" display={['block', 'none']}>
              <CaretRightIcon aria-hidden="true" size={20} />
            </Box>
          </Flex>
        )
      })}
    </VStack>
  )
}
