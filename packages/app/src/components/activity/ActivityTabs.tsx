'use client'

import { Tab, TabList, TabPanel, TabTrigger } from '@devup-ui/components'
import { css, Flex, Text } from '@devup-ui/react'
import { ClockIcon } from '@phosphor-icons/react/dist/ssr/Clock'
import type { ReactNode } from 'react'

import { RECORD_KINDS, type RecordKind } from '@/lib/audit-log'

import type { ActivityText } from './activity-text'

/** The kinds of records, and for how long the shown ones are kept. */
export function ActivityTabs({
  children,
  onChange,
  text,
  value,
  years,
}: {
  children: ReactNode
  onChange: (kind: RecordKind) => void
  text: ActivityText
  value: RecordKind
  years?: number
}) {
  return (
    <Tab
      className={css({ display: 'flex', flexDirection: 'column', gap: '16px' })}
      onValueChange={(kind) => onChange(kind as RecordKind)}
      value={value}
    >
      <Flex
        alignItems={['stretch', 'flex-end']}
        borderBottom="solid 1px $border"
        flexDirection={['column', 'row']}
        gap="24px"
      >
        <TabList
          aria-label={text.title}
          className={css({
            backgroundImage: 'none',
            flex: ['none', '1'],
            gap: '24px',
            m: '-3px',
            minW: '0',
          })}
          colors={{
            primaryText: 'var(--link)',
            text: 'var(--caption)',
          }}
        >
          {RECORD_KINDS.map((kind) => (
            <TabTrigger
              key={kind}
              className={css({
                fontSize: '15px',
                fontWeight: '600',
                h: '46px',
                letterSpacing: 'inherit',
                pb: '2px',
                pt: '0',
                px: '4px',
                typography: 'body600',
                whiteSpace: 'nowrap',
              })}
              value={kind}
            >
              {text.kinds[kind]}
            </TabTrigger>
          ))}
        </TabList>
        <Flex
          alignItems="center"
          color="$caption"
          gap="6px"
          justifyContent="flex-end"
          minH="30px"
          pb="12px"
          visibility={years ? 'visible' : 'hidden'}
        >
          <ClockIcon aria-hidden="true" size={16} />
          <Text typography="caption">{text.keptFor(years ?? 1)}</Text>
        </Flex>
      </Flex>
      <TabPanel className={css({ p: '0' })} value={value}>
        {children}
      </TabPanel>
    </Tab>
  )
}
