'use client'

import { Box, Text, VStack } from '@devup-ui/react'
import { useRouter } from 'next/navigation'

import { Button } from '@/components/common/Button'
import {
  Modal,
  ModalActions,
  ModalBody,
  useCloseModal,
} from '@/components/common/Modal'
import { usePlugins } from '@/components/layout/build-context'
import { momentAt } from '@/lib/days'
import { useLocale } from '@/lib/locale'
import type { People } from '@/lib/plugin-parts'

import { activityText } from './activity-text'
import type { AuditRecord, RecordKind } from './api'
import { browserOf, describe, whoDid } from './describe'

/** A whole record, with what the list has no room for. Figma: 238:62246. */
export function ActivityDetail({
  kind,
  onClose,
  people,
  record,
  timeZone,
}: {
  kind: RecordKind
  onClose: () => void
  people: People
  record: AuditRecord
  timeZone: string
}) {
  const locale = useLocale()
  const text = activityText(locale)
  const {
    by,
    conditions,
    hint,
    more = [],
    notes,
    numbers,
    open,
    subject,
  } = describe(record, {
    locale,
    people,
    plugins: usePlugins(),
    timeZone,
  })
  const action = record.action ? text.actions[record.action] : text.other
  const note =
    hint ??
    (record.action === 'signInFailed'
      ? !record.actor && text.once.unknown
      : (record.action === 'locked' || record.action === 'addressRefused') &&
        text.once[record.action])
  // Neither has an address: a command on the server, and people of the site.
  const isElsewhere = kind !== 'access' && !record.actor

  const rows: [string, string | string[]][] = [
    [text.time, momentAt(record.createdAt, timeZone)],
    [text.person, whoDid({ ...record, kind }, people, locale, by)],
  ]
  const address = record.address ?? text.notKept
  if (kind === 'access') {
    rows.push(
      [text.result, action],
      [text.address, address],
      [text.browser, browserOf(record, locale)],
    )
  } else {
    if (!isElsewhere) rows.push([text.address, address])
    rows.push([text.whatAndTarget, `${action} · ${subject}`])
    if (notes.length > 0) {
      rows.push([kind === 'personal' ? text.reason : text.changes, notes])
    }
    rows.push(
      ...more.map(({ label, value }) => [label, value] as [string, string]),
    )
    if (conditions) rows.push([text.conditions, conditions])
  }

  return (
    <Modal onClose={onClose} title={text.detail}>
      <ModalBody>
        <VStack as="dl" m="0">
          {rows.map(([label, value], index) => (
            <Row key={label} first={index === 0} label={label}>
              {[value].flat()}
            </Row>
          ))}
          {numbers && (
            <Row label={text.numbers(numbers.count)} long>
              {[numbers.list]}
            </Row>
          )}
          {note && (
            <Text
              as="dd"
              color="$caption"
              m="0"
              typography="caption600"
              wordBreak="keep-all"
            >
              {note}
            </Text>
          )}
        </VStack>
      </ModalBody>
      <Buttons close={text.close} open={open} />
    </Modal>
  )
}

function Row({
  children,
  first = false,
  label,
  long = false,
}: {
  /** One line each. */
  children: string[]
  first?: boolean
  label: string
  /** Scrolls instead of growing without end. */
  long?: boolean
}) {
  return (
    <VStack
      borderTop={first ? 'none' : 'solid 1px $borderLight'}
      gap="4px"
      pb="12px"
      pt={first ? '0' : '12px'}
    >
      <Text as="dt" color="$caption" typography="caption600">
        {label}
      </Text>
      <Box
        aria-label={long ? label : undefined}
        as="dd"
        m="0"
        maxH={long ? '160px' : 'none'}
        overflowY={long ? 'auto' : 'visible'}
        // So the keyboard can scroll it.
        tabIndex={long ? 0 : undefined}
      >
        {children.map((line) => (
          <Text
            key={line}
            as="div"
            color="$text"
            overflowWrap="anywhere"
            typography="body"
            wordBreak="keep-all"
          >
            {/* A shortened address stays in one piece. */}
            {line.replaceAll('…', '\u2060…\u2060')}
          </Text>
        ))}
      </Box>
    </VStack>
  )
}

function Buttons({
  close,
  open,
}: {
  close: string
  /** A page that tells more. */
  open?: { href: string; label: string }
}) {
  const router = useRouter()
  return (
    <ModalActions>
      {open && (
        <Button onClick={() => router.push(open.href)} variant="secondary">
          {open.label}
        </Button>
      )}
      <Button onClick={useCloseModal()} variant="secondary">
        {close}
      </Button>
    </ModalActions>
  )
}
