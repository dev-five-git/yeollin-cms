'use client'

import { Box, Flex, Text, VStack } from '@devup-ui/react'
import { useQueries, useQueryClient } from '@tanstack/react-query'
import { useState } from 'react'

import { Alert } from '@/components/common/Alert'
import { Button } from '@/components/common/Button'
import {
  Modal,
  ModalActions,
  ModalBody,
  useCloseModal,
} from '@/components/common/Modal'
import { SelectField } from '@/components/common/SelectField'
import { useLocale } from '@/lib/locale'
import { showToast } from '@/lib/toast'

import { MONTHS, outlookQuery, request, type RetentionPeriod } from './api'
import { type DisposalText, periodName } from './disposal-text'

interface PeriodsDialogProps {
  onClose: () => void
  onSaved: () => void
  periods: RetentionPeriod[]
  /** How many lines have their day already. */
  planned: number
  text: DisposalText
}

/** For how long each kind of data stays. Figma: 23:56612, 292:161156, and 305:183937. */
export function PeriodsDialog(props: PeriodsDialogProps) {
  const [busy, setBusy] = useState(false)
  return (
    <Modal
      locked={busy}
      long
      onClose={props.onClose}
      title={props.text.periods.label}
    >
      <PeriodsForm {...props} busy={busy} onBusy={setBusy} />
    </Modal>
  )
}

function PeriodsForm({
  busy,
  onBusy,
  onSaved,
  periods,
  planned,
  text,
}: PeriodsDialogProps & {
  busy: boolean
  onBusy: (busy: boolean) => void
}) {
  const locale = useLocale()
  const client = useQueryClient()
  const close = useCloseModal()
  const words = text.periods
  // Stays as it was when the dialog opened, whatever others do meanwhile.
  const [before] = useState(periods)
  const [chosen, setChosen] = useState(() =>
    Object.fromEntries(before.map(({ kind, months }) => [kind, months])),
  )
  const changed = before.filter(({ kind, months }) => chosen[kind] !== months)
  /** Those that begin or stop going by themselves, which is more than another period. */
  const turned = changed.filter(
    ({ kind, months }) => months === null || chosen[kind] === null,
  )
  const queries = turned.map(({ kind }) => outlookQuery(kind, chosen[kind]))
  const outlooks = useQueries({ queries })

  const warnings = turned.flatMap(({ endless, kind, months, title }, index) => {
    const outlook = outlooks[index].data
    if (!outlook) return []
    const name = title[locale]
    if (months !== null) {
      if (outlook.planned === 0) return []
      return {
        description: endless?.[locale],
        kind,
        title: words.off(name, outlook.planned),
      }
    }
    return {
      description: [
        outlook.overdue > 0 && words.first.overdue(name, outlook.overdue),
        words.first.stays,
      ]
        .filter(Boolean)
        .join(' '),
      kind,
      title: words.first.title(name),
    }
  })
  const showsPlanned =
    planned > 0 && (turned.length === 0 || changed.length > turned.length)

  const save = async () => {
    if (busy) return
    if (changed.length === 0) return close()
    onBusy(true)
    try {
      // Nobody should save before the numbers are there, as this cannot be undone.
      await Promise.all(queries.map((query) => client.fetchQuery(query)))
      await request('/periods', 'PATCH', {
        periods: changed.map(({ kind }) => ({ kind, months: chosen[kind] })),
      })
      onSaved()
      close()
    } catch {
      showToast(words.failed, 'error')
      onBusy(false)
    }
  }

  return (
    <>
      <ModalBody>
        <VStack>
          {before.map((period, index) => {
            const { exceptions, from, kind, title } = period
            const id = `period-${kind}`
            const choices = [period.atOnce ? 0 : null, ...MONTHS]
            return (
              <Flex
                key={kind}
                alignItems={['stretch', 'center']}
                borderBottom={
                  index < before.length - 1 ? 'solid 1px $borderLight' : 'none'
                }
                flexDirection={['column', 'row']}
                gap={['12px', '16px']}
                justifyContent="space-between"
                py="20px"
              >
                <VStack gap="4px" w={['100%', '200px']}>
                  <Text
                    as="label"
                    color="$title"
                    htmlFor={id}
                    typography="body600"
                    wordBreak="keep-all"
                  >
                    {title[locale]}
                  </Text>
                  <Text
                    color="$caption"
                    typography="caption"
                    whiteSpace="pre-line"
                    wordBreak="keep-all"
                  >
                    {[from[locale], exceptions?.note[locale]]
                      .filter(Boolean)
                      .join('\n')}
                  </Text>
                </VStack>
                <Box w={['100%', '200px']}>
                  <SelectField
                    disabled={busy}
                    hideLabel
                    id={id}
                    label={`${title[locale]}, ${from[locale]}`}
                    onChange={(value) =>
                      setChosen({
                        ...chosen,
                        [kind]: value === '' ? null : Number(value),
                      })
                    }
                    options={choices.map((months) => ({
                      label: periodName(period, months, locale),
                      value: months === null ? '' : String(months),
                    }))}
                    value={String(chosen[kind] ?? '')}
                  />
                </Box>
              </Flex>
            )
          })}
        </VStack>
        {warnings.map(({ kind, ...warning }) => (
          <Alert key={kind} {...warning} tone="warning" />
        ))}
        {showsPlanned && (
          <Alert
            description={words.planned.text}
            title={words.planned.title(planned)}
            tone="info"
          />
        )}
        <Text color="$caption" typography="caption" wordBreak="keep-all">
          {words.note}
        </Text>
      </ModalBody>
      <ModalActions>
        <Button disabled={busy} onClick={close} variant="secondary">
          {text.cancel}
        </Button>
        <Button aria-busy={busy} disabled={busy} onClick={() => void save()}>
          {busy ? words.saving : words.save}
        </Button>
      </ModalActions>
    </>
  )
}
