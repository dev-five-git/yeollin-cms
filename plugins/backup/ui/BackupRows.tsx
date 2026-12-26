'use client'

import { Box, Flex, Text, VStack } from '@devup-ui/react'
import { ArrowDownIcon } from '@phosphor-icons/react/dist/ssr/ArrowDown'
import type { ReactNode } from 'react'

import { Badge } from '@/components/common/Badge'
import { Button } from '@/components/common/Button'
import { Skeleton } from '@/components/common/Skeleton'
import { cell, head } from '@/components/list/table'
import { showToast } from '@/lib/toast'

import type { Backup } from './api'
import type { BackupText } from './backup-text'
import { sizeOf } from './size'

const LOADING_ROWS = [0, 1, 2]

/** All backups: a table, or cards where that has no room. Figma: 10:37956, 124:184106,
 * 340:198997, and 361:207381 with a folder that nobody can write to. */
export function BackupRows({
  busy,
  canRestore,
  message,
  onOpen,
  refused,
  rows,
  text,
  time,
}: {
  /** Nothing can begin until the server is done with another one. */
  busy: boolean
  canRestore: boolean
  /** In place of the rows. */
  message?: ReactNode
  onOpen: (name: 'delete' | 'download' | 'restore', backup: Backup) => void
  /** Why nothing in the folder can change. Those in it can still be downloaded. */
  refused?: string
  /** Nothing while they load. */
  rows?: Backup[]
  text: BackupText
  time: (moment: string) => string
}) {
  const words = text.list
  const kind = ({ kind }: Backup) => (
    <Badge tone={kind === 'manual' ? 'primary' : 'neutral'}>
      {text.kinds[kind]}
    </Badge>
  )
  /** Only breaks between the day and the time. */
  const moment = ({ madeAt }: Backup) =>
    time(madeAt)
      .split(' ')
      .flatMap((part, index) => [
        index > 0 && ' ',
        <Text key={part} as="span" whiteSpace="nowrap">
          {part}
        </Text>,
      ])
  const damaged = <Badge tone="error">{text.damaged.badge}</Badge>

  const buttons = (backup: Backup) => {
    const at = time(backup.madeAt)
    const damage = backup.isDamaged ? text.damaged.refused : undefined
    const unable = canRestore ? undefined : text.restore.unable
    const all = [
      { ...text.download, name: 'download', why: damage },
      { ...text.restore, name: 'restore', why: damage ?? refused ?? unable },
      { ...text.delete, name: 'delete', why: refused },
    ] as const
    return all.map(({ label, labelOf, name, why }) => (
      <Button
        key={name}
        aria-disabled={why ? true : undefined}
        aria-haspopup={why ? undefined : 'dialog'}
        aria-label={labelOf(at)}
        disabled={busy}
        {...{ [`data-${name}`]: '' }}
        onClick={() => (why ? showToast(why, 'error') : onOpen(name, backup))}
        size="sm"
        variant="secondary"
      >
        {label}
      </Button>
    ))
  }

  return (
    <>
      <Box
        border="solid 1px $borderLight"
        borderRadius="12px"
        display={['none', null, 'block']}
        overflowX="auto"
      >
        <Box
          aria-label={words.title}
          as="table"
          borderCollapse="collapse"
          selectors={{
            '& :is(td, th)': { px: [null, null, '10px', '16px'] },
            '& tbody tr:last-child td': { borderBottom: 0 },
          }}
          w="100%"
        >
          <thead>
            <Box as="tr" bg="$gray100" h="48px">
              <Box {...head} aria-sort="descending" as="th" scope="col">
                <Flex alignItems="center" gap="4px">
                  {words.made}
                  <Flex color="$link">
                    <ArrowDownIcon aria-hidden="true" size={16} />
                  </Flex>
                </Flex>
              </Box>
              <Box
                {...head}
                as="th"
                scope="col"
                w={[null, null, null, '100px']}
              >
                {words.kind}
              </Box>
              <Box
                {...head}
                as="th"
                scope="col"
                w={[null, null, '88px', '160px']}
                whiteSpace={[null, null, 'normal', 'nowrap']}
                wordBreak="keep-all"
              >
                {words.size}
              </Box>
              <Box
                {...head}
                as="th"
                scope="col"
                w={[null, null, null, '160px']}
              >
                {words.goesOn}
              </Box>
              <Box
                {...head}
                aria-label={text.actions}
                as="th"
                scope="col"
                w={[null, null, null, '240px']}
              />
            </Box>
          </thead>
          <tbody>
            {message && (
              <tr>
                <Box as="td" colSpan={5} p="0">
                  {message}
                </Box>
              </tr>
            )}
            {!message &&
              !rows &&
              LOADING_ROWS.map((row) => (
                <Box key={row} as="tr" h="56px">
                  <Box {...cell} as="td" colSpan={5}>
                    <Skeleton height="12px" width="320px" />
                  </Box>
                </Box>
              ))}
            {!message &&
              rows?.map((backup) => (
                <Box
                  key={backup.id}
                  as="tr"
                  color="$text"
                  h="56px"
                  typography="body"
                >
                  <Box {...cell} as="td">
                    <Flex alignItems="center" flexWrap="wrap" gap="4px 8px">
                      <Text>{moment(backup)}</Text>
                      {backup.isDamaged && damaged}
                    </Flex>
                  </Box>
                  <Box {...cell} as="td">
                    <Flex>{kind(backup)}</Flex>
                  </Box>
                  <Box {...cell} as="td" whiteSpace="nowrap">
                    {sizeOf(backup.size)}
                  </Box>
                  <Box
                    {...cell}
                    as="td"
                    whiteSpace={backup.goesOn ? 'nowrap' : 'normal'}
                    wordBreak="keep-all"
                  >
                    {backup.goesOn ?? words.later}
                  </Box>
                  <Box {...cell} as="td">
                    <Flex gap="8px" justifyContent="flex-end">
                      {buttons(backup)}
                    </Flex>
                  </Box>
                </Box>
              ))}
          </tbody>
        </Box>
      </Box>

      {message ? (
        <Box display={['block', null, 'none']}>{message}</Box>
      ) : (
        <VStack
          as="ul"
          display={['flex', null, 'none']}
          gap="8px"
          listStyle="none"
          m="0"
          p="0"
        >
          {!rows &&
            LOADING_ROWS.map((row) => (
              <Box key={row} as="li" h={['161px', '99px']}>
                <Skeleton height="100%" width="100%" />
              </Box>
            ))}
          {rows?.map((backup) => (
            <Flex
              key={backup.id}
              alignItems={['stretch', 'center']}
              as="li"
              border="solid 1px $borderLight"
              borderRadius="12px"
              flexDirection={['column', 'row']}
              gap={['10px', '16px']}
              p="16px"
            >
              <VStack flex={['none', '1']} gap="6px" minW="0">
                <Text color="$title" typography="body600">
                  {moment(backup)}
                </Text>
                <Text
                  color="$caption"
                  typography="caption"
                  wordBreak="keep-all"
                >
                  {[sizeOf(backup.size), words.goesOnShort(backup.goesOn)].join(
                    ' · ',
                  )}
                </Text>
                <Flex flexWrap="wrap" gap="6px 8px">
                  {kind(backup)}
                  {backup.isDamaged && damaged}
                </Flex>
              </VStack>
              <Flex
                gap="8px"
                selectors={{ '& > button': { flex: ['1', 'none'] } }}
              >
                {buttons(backup)}
              </Flex>
            </Flex>
          ))}
        </VStack>
      )}
    </>
  )
}
