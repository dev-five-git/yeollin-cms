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
  ModalGuard,
  useCloseModal,
} from '@/components/common/Modal'
import { SelectField } from '@/components/common/SelectField'
import { useLocale } from '@/lib/locale'
import { RETENTION_MONTHS } from '@/lib/retention'
import { showToast } from '@/lib/toast'

import {
  type Outlook,
  outlookQuery,
  request,
  type RetentionPeriod,
} from './api'
import { type DisposalText, periodName } from './disposal-text'

const counted = (text: string, count: number) =>
  text.replace('{count}', count.toLocaleString())

/** The numbers have to be there before it can be saved. */
type Busy = 'checking' | 'saving' | undefined

interface PeriodsDialogProps {
  onClose: () => void
  onSaved: () => void
  periods: RetentionPeriod[]
  /** How much has its day already. */
  planned: number
  text: DisposalText
}

/** For how long each kind of data stays. Figma: 23:56612, 292:161156, 305:183937,
 * and 313:187452. */
export function PeriodsDialog(props: PeriodsDialogProps) {
  const [busy, setBusy] = useState<Busy>()
  return (
    <Modal
      locked={Boolean(busy)}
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
  busy: Busy
  onBusy: (busy: Busy) => void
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

  /** What to know before it is saved, as far as the numbers are there. */
  const warningsOf = (found: (Outlook | undefined)[]) =>
    turned.flatMap(({ endless, intake, kind, months, title }, index) => {
      const outlook = found[index]
      if (!outlook) return []
      const name = title[locale]
      if (months !== null) {
        if (outlook.planned === 0) return []
        return {
          description: endless?.[locale],
          kind,
          title: intake
            ? counted(intake.off[locale], outlook.planned)
            : words.off(name, outlook.planned),
        }
      }
      const overdue = intake
        ? counted(intake.firstOverdue[locale], outlook.overdue)
        : words.first.overdue(name, outlook.overdue)
      return {
        description: [
          outlook.overdue > 0 && overdue,
          intake ? intake.firstNote[locale] : words.first.stays,
        ]
          .filter(Boolean)
          .join(' '),
        kind,
        title: intake ? intake.first[locale] : words.first.title(name),
      }
    })
  const warnings = warningsOf(outlooks.map(({ data }) => data))
  /** Those that get another period. */
  const moved = changed.filter((period) => !turned.includes(period))
  const showsPlanned =
    planned > 0 && (changed.length === 0 || moved.some(({ intake }) => !intake))

  const save = async () => {
    if (busy) return
    if (changed.length === 0) return close()
    onBusy('checking')
    try {
      const found = await Promise.all(
        queries.map((query) => client.fetchQuery(query)),
      )
      // Nobody can take it back, so people have to see everything before they press it.
      if (JSON.stringify(warningsOf(found)) !== JSON.stringify(warnings)) {
        return onBusy(undefined)
      }
      onBusy('saving')
      await request('/periods', 'PATCH', {
        periods: changed.map(({ kind }) => ({ kind, months: chosen[kind] })),
      })
      onSaved()
      close()
    } catch {
      showToast(words.failed, 'error')
      onBusy(undefined)
    }
  }

  return (
    <>
      <ModalBody>
        <VStack>
          {before.map((period, index) => {
            const { exceptions, from, kind, title } = period
            const id = `period-${kind}`
            const choices = [period.atOnce ? 0 : null, ...RETENTION_MONTHS]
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
                    disabled={Boolean(busy)}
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
        {moved.map(
          ({ intake, kind }) =>
            intake && (
              <Alert
                key={kind}
                description={intake.changedNote[locale]}
                title={intake.changed[locale]}
                tone="info"
              />
            ),
        )}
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
        <Button disabled={Boolean(busy)} onClick={close} variant="secondary">
          {text.cancel}
        </Button>
        <Button
          aria-busy={Boolean(busy)}
          disabled={Boolean(busy)}
          onClick={() => void save()}
        >
          {busy ? words[busy] : words.save}
        </Button>
      </ModalActions>
      <ModalGuard changed={changed.length > 0} />
    </>
  )
}
