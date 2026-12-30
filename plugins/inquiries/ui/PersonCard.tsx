import { css, Flex, Text, VStack } from '@devup-ui/react'
import Link from 'next/link'
import type { ReactNode } from 'react'

import { Card } from '@/components/common/Card'

import type { InquiryDetail } from './api'
import type { DetailText } from './detail-text'
import type { InquiriesText } from './inquiries-text'

/** Who has asked. Figma: 10:34856, and 292:163630 for someone who is no member. */
export function PersonCard({
  detail: { email, hasMembers, member, name },
  listText,
  text,
}: {
  detail: InquiryDetail
  listText: InquiriesText
  text: DetailText
}) {
  const rows: { action?: ReactNode; label: string; value: string }[] = [
    { label: listText.columns.name, value: name },
    { label: listText.columns.email, value: email },
    ...(hasMembers
      ? [
          {
            action: member && (
              <Link
                className={css({
                  // 44px for fingers.
                  _before: {
                    content: '""',
                    display: ['block', 'none'],
                    inset: '-5px -3px',
                    pos: 'absolute',
                  },
                  _focusVisible: {
                    boxShadow:
                      '0 0 0 2px $containerBackground, 0 0 0 4px $primary',
                    outline: 'none',
                  },
                  _hover: { bg: '$gray100' },
                  alignItems: 'center',
                  bg: '$containerBackground',
                  border: 'solid 1px $border',
                  borderRadius: '8px',
                  color: '$text',
                  display: 'inline-flex',
                  flexShrink: 0,
                  h: ['36px', '32px'],
                  pos: 'relative',
                  px: '8px',
                  textDecoration: 'none',
                  typography: 'caption600',
                  whiteSpace: 'nowrap',
                })}
                href={member.page}
              >
                {text.member.open}
              </Link>
            ),
            label: text.member.label,
            value: member
              ? (member.name ?? text.member.nameless)
              : text.member.none,
          },
        ]
      : []),
    { label: text.consent.label, value: text.consent.given },
  ]
  return (
    <Card gap="8px" title={text.person}>
      <VStack as="dl" m="0">
        {rows.map(({ action, label, value }, index) => (
          <Flex
            key={label}
            alignItems="center"
            borderTop={index > 0 ? 'solid 1px $borderLight' : 'none'}
            gap="16px"
            py="10px"
          >
            <Text
              as="dt"
              color="$caption"
              flexShrink={0}
              typography="body"
              w="104px"
              wordBreak="keep-all"
            >
              {label}
            </Text>
            <Flex
              alignItems="center"
              as="dd"
              flex="1"
              gap="16px"
              m="0"
              minW="0"
            >
              <Text
                color="$text"
                flex="1"
                minW="0"
                overflowWrap="anywhere"
                typography="body"
              >
                {value}
              </Text>
              {action}
            </Flex>
          </Flex>
        ))}
      </VStack>
    </Card>
  )
}
