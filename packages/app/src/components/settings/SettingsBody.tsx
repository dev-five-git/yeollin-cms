'use client'

import { Flex, VStack } from '@devup-ui/react'
import { ArrowCounterClockwiseIcon } from '@phosphor-icons/react/dist/ssr/ArrowCounterClockwise'
import { WifiSlashIcon } from '@phosphor-icons/react/dist/ssr/WifiSlash'
import type { ReactNode } from 'react'

import { BottomBar } from '@/components/common/BottomBar'
import { Button } from '@/components/common/Button'
import { Card } from '@/components/common/Card'
import { LeaveGuard } from '@/components/common/LeaveGuard'
import { Skeleton } from '@/components/common/Skeleton'
import { PageBody } from '@/components/layout/PageBody'
import { ListMessage } from '@/components/list/ListMessage'
import { useLocale } from '@/lib/locale'

import { pluginText } from './plugin-text'

/** Settings with one button that saves all of them. */
export function SettingsBody({
  action,
  actionBelow = false,
  back,
  changed,
  children,
  failed,
  inMenu = false,
  onRetry,
  onSave,
  ready,
  saving,
  title,
}: {
  /** Next to the button that saves, or alone at the top on mobile. */
  action?: ReactNode
  /** On mobile it is next to the button that saves as well, at the bottom. */
  actionBelow?: boolean
  /** Where people came from, if not from the list of plugins. */
  back?: { href: string; label: string }
  /** Whether something would be lost by leaving. */
  changed: boolean
  children: ReactNode
  failed: boolean
  /** The page has an entry of its own instead of coming from the list of plugins. */
  inMenu?: boolean
  onRetry: () => void
  onSave: () => void
  ready: boolean
  saving: boolean
  title: string
}) {
  const text = pluginText(useLocale())
  const saveButton = (
    <Button aria-busy={saving} disabled={!ready || saving} onClick={onSave}>
      {text.save}
    </Button>
  )
  return (
    <PageBody
      action={
        <Flex flexShrink={0} gap="12px">
          {action && (
            <Flex display={[actionBelow ? 'none' : 'flex', 'flex']}>
              {action}
            </Flex>
          )}
          <Flex display={['none', 'flex']}>{saveButton}</Flex>
        </Flex>
      }
      back={
        inMenu
          ? undefined
          : (back ?? { href: '/settings/plugins', label: text.back })
      }
      narrow
      title={title}
    >
      {changed && <LeaveGuard />}
      {failed ? (
        <Card>
          <ListMessage
            failed
            icon={<WifiSlashIcon size={24} />}
            title={text.failed}
          >
            <Button
              icon={<ArrowCounterClockwiseIcon aria-hidden="true" size={20} />}
              onClick={onRetry}
              variant="secondary"
            >
              {text.retry}
            </Button>
          </ListMessage>
        </Card>
      ) : ready ? (
        children
      ) : (
        <VStack gap={['16px', '24px']}>
          <Skeleton height="160px" width="100%" />
        </VStack>
      )}
      <BottomBar>
        {actionBelow && action}
        {saveButton}
      </BottomBar>
    </PageBody>
  )
}
