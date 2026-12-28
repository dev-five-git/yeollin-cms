'use client'

import { Box, Flex, Text, VStack } from '@devup-ui/react'
import { ArrowDownIcon } from '@phosphor-icons/react/dist/ssr/ArrowDown'
import type { MouseEvent } from 'react'

import { Badge, type BadgeProps } from '@/components/common/Badge'
import { Skeleton } from '@/components/common/Skeleton'
import { usePlugins } from '@/components/layout/build-context'
import { momentAt } from '@/lib/days'
import { useLocale } from '@/lib/locale'
import type { People } from '@/lib/plugin-parts'
import { marksText } from '@/lib/press-row'

import { activityText } from './activity-text'
import type { AuditAction, AuditRecord, RecordKind } from './api'
import { browserOf, describe, whoDid } from './describe'

const TONES: Record<AuditAction, BadgeProps['tone']> = {
  accountCreated: 'success',
  approved: 'success',
  editsDropped: 'warning',
  rejected: 'error',
  reviewCancelled: 'neutral',
  reviewRequested: 'warning',
  addressRefused: 'error',
  created: 'success',
  deleted: 'error',
  purged: 'error',
  restored: 'success',
  downloaded: 'warning',
  edited: 'primary',
  locked: 'error',
  otpDisabled: 'warning',
  otpReset: 'warning',
  passwordReset: 'warning',
  published: 'info',
  recovered: 'warning',
  renamed: 'primary',
  roleChanged: 'primary',
  secondStepFailed: 'warning',
  sent: 'info',
  settingsChanged: 'primary',
  signedIn: 'success',
  signedOut: 'neutral',
  signInFailed: 'warning',
  unpublished: 'neutral',
  uploaded: 'success',
  viewed: 'info',
}

const cell = {
  borderBottom: 'solid 1px $borderLight',
  px: '16px',
  py: '8px',
  textAlign: 'left',
} as const
const cut = {
  overflow: 'hidden',
  textOverflow: 'ellipsis',
  whiteSpace: 'nowrap',
} as const

/** The records as a table, or as cards on mobile. Each opens as a whole. */
export function RecordRows({
  kind,
  onOpen,
  people,
  records,
  timeZone,
}: {
  kind: RecordKind
  onOpen: (record: AuditRecord) => void
  people: People
  /** Left out while they load. */
  records?: AuditRecord[]
  timeZone: string
}) {
  const locale = useLocale()
  const text = activityText(locale)
  const plugins = usePlugins()
  const heads: { title: string; width?: string }[] = {
    access: [
      { title: text.result, width: '160px' },
      { title: 'IP', width: '180px' },
      { title: text.browser },
    ],
    change: [
      { title: text.action, width: '160px' },
      { title: text.target },
      { title: text.changes },
    ],
    personal: [
      { title: text.action, width: '120px' },
      { title: text.target },
      { title: text.reason },
    ],
  }[kind]

  const rows = records?.map((record) => {
    const { by, short, target } = describe(record, {
      locale,
      people,
      plugins,
      timeZone,
    })
    return {
      badge: (
        <Badge tone={record.action ? TONES[record.action] : 'neutral'}>
          {record.action ? text.actions[record.action] : text.other}
        </Badge>
      ),
      cells:
        kind === 'access'
          ? [record.address ?? text.notKept, browserOf(record, locale)]
          : [target, short || '-'],
      name: record.actor && people[record.actor],
      record,
      time: momentAt(record.createdAt, timeZone),
      who: whoDid({ ...record, kind }, people, locale, by),
    }
  })

  return (
    <>
      <Box
        bg="$containerBackground"
        border="solid 1px $borderLight"
        borderRadius="12px"
        display={['none', 'block']}
        overflowX="auto"
      >
        <Box
          aria-label={text.kinds[kind]}
          as="table"
          borderCollapse="collapse"
          minW="880px"
          tableLayout="fixed"
          w="100%"
        >
          <thead>
            <Box as="tr" bg="$gray100" h="48px">
              {[
                { sorted: true, title: text.time, width: '200px' },
                { title: text.person, width: '160px' },
                ...heads,
              ].map(({ title, width, ...head }) => (
                <Box
                  key={title}
                  {...cell}
                  aria-sort={'sorted' in head ? 'descending' : undefined}
                  as="th"
                  borderColor="$border"
                  color="$text"
                  scope="col"
                  style={{ width }}
                  typography="body700"
                >
                  <Flex alignItems="center" gap="4px">
                    {title}
                    {'sorted' in head && (
                      <Flex color="$link">
                        <ArrowDownIcon aria-hidden="true" size={16} />
                      </Flex>
                    )}
                  </Flex>
                </Box>
              ))}
            </Box>
          </thead>
          <tbody>
            {!rows &&
              [0, 1, 2, 3, 4].map((row) => (
                <Box key={row} as="tr" h="58px">
                  <Box {...cell} as="td" colSpan={heads.length + 2}>
                    <Skeleton height="12px" width="320px" />
                  </Box>
                </Box>
              ))}
            {rows?.map(({ badge, cells, name, record, time, who }) => (
              <Box
                key={record.id}
                _hover={{ bg: '$rowHover' }}
                as="tr"
                cursor="pointer"
                h="58px"
                onClick={({ currentTarget }: MouseEvent<HTMLElement>) => {
                  if (marksText(currentTarget)) return
                  // The focus comes back to it when the record closes.
                  currentTarget.querySelector('button')?.focus()
                  onOpen(record)
                }}
                transition="background-color 160ms"
              >
                <Box {...cell} as="td">
                  <Box
                    _focusVisible={{
                      boxShadow: '0 0 0 2px $primary',
                      outline: 'none',
                    }}
                    aria-haspopup="dialog"
                    aria-label={text.open(time)}
                    as="button"
                    bg="transparent"
                    border="none"
                    borderRadius="4px"
                    color="$text"
                    cursor="pointer"
                    p="0"
                    type="button"
                    typography="body"
                    whiteSpace="nowrap"
                  >
                    {time}
                  </Box>
                </Box>
                <Box {...cell} as="td" title={who}>
                  <Text {...cut} as="div" color="$text" typography="body">
                    {name || who}
                  </Text>
                  {name && (
                    <Text
                      {...cut}
                      as="div"
                      color="$caption"
                      typography="caption"
                    >
                      {record.actor}
                    </Text>
                  )}
                </Box>
                <Box {...cell} as="td">
                  <Flex>{badge}</Flex>
                </Box>
                {cells.map((value, index) => (
                  <Box
                    key={index}
                    {...cell}
                    {...cut}
                    as="td"
                    // What was changed to something else stands out.
                    color={
                      kind === 'change' && index === 1 && !value.includes('→')
                        ? '$caption'
                        : '$text'
                    }
                    title={value}
                    typography="body"
                  >
                    {value}
                  </Box>
                ))}
              </Box>
            ))}
          </tbody>
        </Box>
      </Box>
      <VStack
        as="ul"
        display={['flex', 'none']}
        gap="8px"
        listStyle="none"
        m="0"
        p="0"
      >
        {!rows &&
          [0, 1, 2, 3].map((card) => (
            <VStack
              key={card}
              as="li"
              bg="$containerBackground"
              border="solid 1px $borderLight"
              borderRadius="12px"
              gap="12px"
              p="16px"
            >
              <Skeleton height="16px" width="160px" />
              <Skeleton height="12px" width="100%" />
            </VStack>
          ))}
        {rows?.map(({ badge, cells, record, time, who }) => (
          <li key={record.id}>
            <VStack
              _focusVisible={{
                boxShadow: '0 0 0 2px $primary',
                outline: 'none',
              }}
              alignItems="flex-start"
              aria-haspopup="dialog"
              as="button"
              bg="$containerBackground"
              border="solid 1px $borderLight"
              borderRadius="12px"
              cursor="pointer"
              gap="6px"
              onClick={() => onOpen(record)}
              p="16px"
              textAlign="left"
              type="button"
              w="100%"
            >
              <Text color="$title" typography="body600">
                {time}
              </Text>
              <Text
                color="$caption"
                overflowWrap="anywhere"
                typography="caption"
              >
                {[who, ...cells.filter((value) => value !== '-')].join(' · ')}
              </Text>
              {badge}
            </VStack>
          </li>
        ))}
      </VStack>
    </>
  )
}
