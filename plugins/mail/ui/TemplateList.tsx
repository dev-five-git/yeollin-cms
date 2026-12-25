import { css, Flex, Text, VStack } from '@devup-ui/react'
import { CaretRightIcon } from '@phosphor-icons/react/dist/ssr/CaretRight'
import { EnvelopeSimpleIcon } from '@phosphor-icons/react/dist/ssr/EnvelopeSimple'
import Link from 'next/link'

import { useLocale } from '@/lib/locale'

import { MAIL_PATH, type MailTemplate } from './api'

/** The kinds of mail. On mobile each one opens on its own. Figma: 124:194416. */
export function TemplateList({
  label,
  shown,
  templates,
}: {
  label: string
  /** ID of the one beside the list. */
  shown?: string
  templates: MailTemplate[]
}) {
  const locale = useLocale()
  return (
    <VStack
      aria-label={label}
      as="nav"
      bg="$containerBackground"
      border="solid 1px $borderLight"
      borderRadius="12px"
      gap="4px"
      p="12px"
    >
      {templates.map(({ id, name }) => {
        const selected = id === shown
        return (
          <Link
            key={id}
            aria-current={selected ? 'true' : undefined}
            className={css({
              _focusVisible: {
                boxShadow: 'inset 0 0 0 2px $primary',
                outline: 'none',
              },
              _hover: {
                bg: ['$gray100', selected ? '$primaryBg' : '$gray100'],
              },
              alignItems: 'center',
              bg: ['transparent', selected ? '$primaryBg' : 'transparent'],
              borderRadius: '8px',
              color: ['$text', selected ? '$link' : '$text'],
              display: 'flex',
              gap: '8px',
              minH: ['48px', '40px'],
              px: '12px',
              py: '8px',
              textDecoration: 'none',
            })}
            href={`${MAIL_PATH}?template=${encodeURIComponent(id)}`}
          >
            <Flex
              color={['$caption', selected ? '$link' : '$caption']}
              flexShrink={0}
            >
              <EnvelopeSimpleIcon aria-hidden="true" size={20} />
            </Flex>
            <Text
              flex="1"
              fontWeight={['400', selected ? '600' : '400']}
              typography="body"
              wordBreak="keep-all"
            >
              {name[locale]}
            </Text>
            <Flex display={['flex', 'none']} flexShrink={0}>
              <CaretRightIcon aria-hidden="true" size={20} />
            </Flex>
          </Link>
        )
      })}
    </VStack>
  )
}
