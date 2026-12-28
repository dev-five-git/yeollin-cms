'use client'

import { Box, Flex, Text, VStack } from '@devup-ui/react'
import { type ReactNode, useState } from 'react'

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
import { showToast } from '@/lib/toast'

import { type BackupSettings, COUNTS, request } from './api'
import type { BackupText } from './backup-text'

interface ScheduleDialogProps {
  onClose: () => void
  onSaved: () => void
  settings: BackupSettings
  text: BackupText
}

/** When the server makes backups by itself. Figma: 340:193057 and 340:193239. */
export function ScheduleDialog(props: ScheduleDialogProps) {
  const [busy, setBusy] = useState(false)
  return (
    <Modal
      locked={busy}
      long
      onClose={props.onClose}
      title={props.text.schedule.labelOf}
    >
      <ScheduleForm {...props} busy={busy} onBusy={setBusy} />
    </Modal>
  )
}

function Row({
  children,
  help,
  id,
  label,
}: {
  children: ReactNode
  help: string
  id: string
  label: string
}) {
  return (
    <Flex
      alignItems={['stretch', 'center']}
      borderBottom="solid 1px $borderLight"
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
          {label}
        </Text>
        <Text color="$caption" typography="caption" wordBreak="keep-all">
          {help}
        </Text>
      </VStack>
      <Box w={['100%', '200px']}>{children}</Box>
    </Flex>
  )
}

function ScheduleForm({
  busy,
  onBusy,
  onSaved,
  settings,
  text,
}: ScheduleDialogProps & {
  busy: boolean
  onBusy: (busy: boolean) => void
}) {
  const close = useCloseModal()
  const words = text.schedule
  // Stays as it was when the dialog opened, whatever others do meanwhile.
  const [before] = useState(settings)
  const [automatic, setAutomatic] = useState(before.automatic)
  const [keep, setKeep] = useState(before.keep)

  const changes = {
    automatic: automatic === before.automatic ? undefined : automatic,
    // Nobody sees it while there are none.
    keep: !automatic || keep === before.keep ? undefined : keep,
  }
  const changed = Object.values(changes).some((change) => change !== undefined)

  const save = async () => {
    if (busy) return
    if (!changed) return close()
    onBusy(true)
    try {
      await request('/settings', 'PATCH', changes)
      onSaved()
      close()
    } catch {
      showToast(words.failed, 'error')
    }
    onBusy(false)
  }

  return (
    <>
      <ModalBody>
        <VStack>
          <Row
            help={words.frequencyHelp}
            id="backup-frequency"
            label={words.frequency}
          >
            <SelectField
              disabled={busy}
              hideLabel
              id="backup-frequency"
              label={words.frequency}
              onChange={(value) => setAutomatic(value === 'daily')}
              options={[
                { label: words.daily, value: 'daily' },
                { label: words.off, value: 'off' },
              ]}
              value={automatic ? 'daily' : 'off'}
            />
          </Row>
          {automatic && (
            <Row help={words.countHelp} id="backup-count" label={words.count}>
              <SelectField
                disabled={busy}
                hideLabel
                id="backup-count"
                label={words.count}
                onChange={(value) => setKeep(Number(value))}
                options={COUNTS.map((count) => ({
                  label: words.counted(count),
                  value: String(count),
                }))}
                value={String(keep)}
              />
            </Row>
          )}
        </VStack>
        {automatic ? (
          <Text color="$caption" typography="caption" wordBreak="keep-all">
            {words.note}
          </Text>
        ) : (
          <Alert
            description={words.offAlert.text}
            title={words.offAlert.title}
            tone="warning"
          />
        )}
      </ModalBody>
      <ModalActions>
        <Button disabled={busy} onClick={close} variant="secondary">
          {text.cancel}
        </Button>
        <Button aria-busy={busy} disabled={busy} onClick={() => void save()}>
          {words.save}
        </Button>
      </ModalActions>
      <ModalGuard changed={changed} />
    </>
  )
}
