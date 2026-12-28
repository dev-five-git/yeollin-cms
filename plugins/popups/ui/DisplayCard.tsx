'use client'

import { Box, Flex, Text, VStack } from '@devup-ui/react'
import { useQueryClient } from '@tanstack/react-query'
import { type ReactNode, useState } from 'react'

import { Button } from '@/components/common/Button'
import { LeaveGuard } from '@/components/common/LeaveGuard'
import { SegmentedControl } from '@/components/common/SegmentedControl'
import { SelectField } from '@/components/common/SelectField'
import { Skeleton } from '@/components/common/Skeleton'
import { Switch } from '@/components/common/Switch'
import { useLocale } from '@/lib/locale'
import { useCurrentUser } from '@/lib/session'
import { showToast } from '@/lib/toast'

import { type Display, popupsKey, request } from './api'
import { popupsText } from './popups-text'

const SECONDS = [3, 5, 7, 10, 15, 20, 30]

function Frame({ children, help }: { children: ReactNode; help: string }) {
  const { display } = popupsText(useLocale())
  return (
    <VStack
      as="section"
      bg="$containerBackground"
      border="solid 1px $borderLight"
      borderRadius="12px"
      gap="16px"
      px="24px"
      py="20px"
    >
      <VStack gap="4px">
        <Text as="h2" color="$title" m="0" typography="body600">
          {display.title}
        </Text>
        <Text color="$caption" typography="caption" wordBreak="keep-all">
          {help}
        </Text>
      </VStack>
      {children}
    </VStack>
  )
}

/**
 * How the site shows all popups. Administrators change it, and the others see it, as it
 * matters for the order of the popups. Figma: 10:31842, 19:51921, 124:178776, 263:95006.
 */
export function DisplayCard({ saved }: { saved?: Display }) {
  const { display: text, save: saveWord } = popupsText(useLocale())
  const user = useCurrentUser()
  const client = useQueryClient()
  const [draft, setDraft] = useState<Partial<Display>>({})
  const [busy, setBusy] = useState(false)

  const now = saved && { ...saved, ...draft }
  if (!now || !user) {
    return (
      <Frame help={text.help}>
        <Skeleton height="40px" width="320px" />
      </Frame>
    )
  }
  const { atOnce, autoAdvance, seconds } = now
  if (user.role !== 'admin') {
    return (
      <Frame help={text.helpOthers}>
        <Text color="$text" typography="body" wordBreak="keep-all">
          {text.now(atOnce, autoAdvance ? seconds : null)}
        </Text>
      </Frame>
    )
  }

  const changed = (Object.keys(draft) as (keyof Display)[]).some(
    (name) => draft[name] !== saved[name],
  )
  const change = (next: Partial<Display>) =>
    setDraft((current) => ({ ...current, ...next }))
  const save = async () => {
    if (busy) return
    setBusy(true)
    try {
      // Only what this person has changed.
      await request('/settings', 'PATCH', draft)
      await client.invalidateQueries({ queryKey: popupsKey })
      setDraft({})
      showToast(text.saved)
    } catch {
      showToast(text.failed, 'error')
    }
    setBusy(false)
  }

  return (
    <Frame help={text.help}>
      {changed && !busy && <LeaveGuard />}
      <Flex
        alignItems={['stretch', 'center']}
        flexDirection={['column', 'row']}
        gap="24px"
      >
        <Flex
          alignItems={['flex-start', 'center']}
          flex="1"
          flexDirection={['column', 'row']}
          flexWrap="wrap"
          gap="24px"
        >
          <Flex alignItems="center" gap="12px">
            <Text color="$text" typography="body">
              {text.atOnce}
            </Text>
            <SegmentedControl
              label={text.atOnce}
              onChange={(value) => change({ atOnce: Number(value) })}
              options={[1, 3].map((count) => ({
                label: text.count(count),
                value: String(count),
              }))}
              value={String(atOnce)}
            />
          </Flex>
          <Flex
            alignItems="center"
            gap="12px"
            minH={['48px', '40px']}
            w={['100%', 'auto']}
          >
            <Text color="$text" typography="body" whiteSpace="nowrap">
              {text.autoAdvance}
            </Text>
            <Switch
              checked={autoAdvance}
              label={text.autoAdvance}
              onChange={(on) => change({ autoAdvance: on })}
              words={text.advances}
            />
            {autoAdvance && (
              <Box flex={['1', '0 0 100px']}>
                <SelectField
                  hideLabel
                  id="popup-seconds"
                  label={text.interval}
                  narrow
                  onChange={(value) => change({ seconds: Number(value) })}
                  options={[...new Set([...SECONDS, saved.seconds])]
                    .sort((a, b) => a - b)
                    .map((value) => ({
                      label: text.seconds(value),
                      value: String(value),
                    }))}
                  value={String(seconds)}
                />
              </Box>
            )}
          </Flex>
        </Flex>
        <Button
          aria-busy={busy}
          disabled={busy}
          onClick={() => void save()}
          variant="secondary"
        >
          {saveWord}
        </Button>
      </Flex>
    </Frame>
  )
}
