import { Flex, Text } from '@devup-ui/react'
import { ArrowCounterClockwiseIcon } from '@phosphor-icons/react/dist/ssr/ArrowCounterClockwise'
import { WifiSlashIcon } from '@phosphor-icons/react/dist/ssr/WifiSlash'

import { Button } from '@/components/common/Button'

import type { DashboardText } from './dashboard-text'

export function WidgetFailure({
  onRetry,
  text,
  title,
}: {
  onRetry: () => void
  text: DashboardText
  title: string
}) {
  return (
    <>
      <Flex alignItems="center" aria-live="polite" gap="8px">
        <Flex color="$error" flexShrink={0}>
          <WifiSlashIcon aria-hidden="true" size={20} />
        </Flex>
        <Text color="$text" typography="body" wordBreak="keep-all">
          {text.failed}
        </Text>
      </Flex>
      <Flex>
        <Button
          aria-label={`${title}: ${text.retry}`}
          icon={
            <Flex color="$caption">
              <ArrowCounterClockwiseIcon aria-hidden="true" size={16} />
            </Flex>
          }
          onClick={onRetry}
          size="sm"
          variant="secondary"
        >
          {text.retry}
        </Button>
      </Flex>
    </>
  )
}
