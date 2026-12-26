'use client'

import { Box, Text, VStack } from '@devup-ui/react'
import { useEffect, useEffectEvent, useState } from 'react'

import { Alert } from '@/components/common/Alert'
import { Modal } from '@/components/common/Modal'
import { type RestoreProgress, watchRestore } from '@/lib/restore'
import { leaveForRestore, renewSession } from '@/lib/session'

import type { BackupText } from './backup-text'

const PAUSE = 1000

/** Nothing once it is over. */
async function progressOf(): Promise<null | RestoreProgress> {
  const response = await fetch('/api/restore')
  if (!response.ok) throw new Error(`restore answered ${response.status}`)
  const { restoring } = (await response.json()) as {
    restoring: null | RestoreProgress
  }
  return restoring
}

/** The backup has nobody who is signed in now, so whoever still is has the data of before. */
async function hasFailed() {
  const response = await fetch('/api/backup')
  if (response.status !== 401) return true
  return renewSession()
}

/** Shows how far the server is, until it is back with the backup. Figma: 56:37745. */
export function RestoringDialog({
  onFailed,
  text: { restoring: words },
  time,
}: {
  onFailed: () => void
  text: BackupText
  /** When the backup was made. */
  time: string
}) {
  const [progress, setProgress] = useState<RestoreProgress>({
    percent: 0,
    step: 'checking',
  })

  const look = useEffectEvent(async () => {
    try {
      const next = await progressOf()
      if (next) {
        setProgress(next)
        return false
      }
      if (await hasFailed()) {
        watchRestore(false)
        onFailed()
      } else await leaveForRestore('restored')
      return true
    } catch {
      // Nobody answers while the server starts again.
      setProgress({ percent: 99, step: 'starting' })
      return false
    }
  })
  useEffect(() => {
    let timer: ReturnType<typeof setTimeout>
    const next = async () => {
      if (!(await look())) timer = setTimeout(() => void next(), PAUSE)
    }
    void next()
    return () => clearTimeout(timer)
  }, [])

  const step = words.steps[progress.step]
  return (
    <Modal
      describedBy="restoring"
      locked
      onClose={() => {}}
      role="alertdialog"
      title={words.title}
    >
      <VStack gap="16px" id="restoring">
        <Text color="$text" typography="body" wordBreak="keep-all">
          {words.note(time)}
        </Text>
        <Box
          appearance="none"
          aria-label={words.title}
          aria-valuetext={`${progress.percent}% · ${step}`}
          as="progress"
          bg="$gray200"
          border="none"
          borderRadius="4px"
          display="block"
          h="8px"
          max={100}
          overflow="hidden"
          selectors={{
            '&::-moz-progress-bar': { bg: '$primary', borderRadius: '4px' },
            '&::-webkit-progress-bar': { bg: '$gray200' },
            '&::-webkit-progress-value': {
              bg: '$primary',
              borderRadius: '4px',
            },
          }}
          value={progress.percent}
          w="100%"
        />
        <Text color="$caption" typography="caption">
          {`${progress.percent}% · ${step}`}
        </Text>
        <Alert
          description={words.maintenance.text}
          title={words.maintenance.title}
          tone="warning"
        />
      </VStack>
    </Modal>
  )
}
