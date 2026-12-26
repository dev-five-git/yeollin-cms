'use client'

import { Flex, Text } from '@devup-ui/react'
import { GearSixIcon } from '@phosphor-icons/react/dist/ssr/GearSix'
import { ShieldCheckIcon } from '@phosphor-icons/react/dist/ssr/ShieldCheck'

import { Badge } from '@/components/common/Badge'
import { Button } from '@/components/common/Button'
import { Card } from '@/components/common/Card'
import { InfoRow, InfoTable } from '@/components/common/InfoTable'
import { useVisit } from '@/lib/leave'
import type { CurrentUser } from '@/lib/session'
import { isoDate } from '@/lib/two-step'

import type { TwoStepText } from './account-text'

/** Figma: CM-04 (10:21813), and once it is on (98:42956). */
export function TwoStepCard({
  text,
  user,
}: {
  text: TwoStepText
  user?: CurrentUser
}) {
  const visit = useVisit()
  const enabledAt = user?.otpEnabledAt
  const isCutOff = typeof user?.recoveryCodesLeft === 'number'
  const Icon = enabledAt ? GearSixIcon : ShieldCheckIcon

  return (
    <Card title={text.title}>
      <InfoTable>
        <InfoRow label={text.status}>
          {user && (
            <Badge
              tone={isCutOff ? 'warning' : enabledAt ? 'success' : 'neutral'}
            >
              {isCutOff
                ? text.disconnected.badge
                : enabledAt
                  ? text.on
                  : text.off}
            </Badge>
          )}
        </InfoRow>
        <InfoRow label={text.app}>
          {user && (
            <Flex
              alignItems={['stretch', 'center']}
              flexDirection={['column', 'row']}
              gap={['8px', '12px']}
              w="100%"
            >
              <Button
                icon={
                  <Flex color="$caption">
                    <Icon aria-hidden="true" size={20} />
                  </Flex>
                }
                onClick={() => visit('/account/two-step')}
                variant="secondary"
              >
                {enabledAt ? text.manage : text.add}
              </Button>
              <Text color="$caption" typography="caption" wordBreak="keep-all">
                {enabledAt ? text.manageHelp(isoDate(enabledAt)) : text.addHelp}
              </Text>
            </Flex>
          )}
        </InfoRow>
      </InfoTable>
    </Card>
  )
}
