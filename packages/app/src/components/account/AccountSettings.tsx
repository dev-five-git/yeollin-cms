'use client'

import { Text } from '@devup-ui/react'

import { Badge } from '@/components/common/Badge'
import { Card } from '@/components/common/Card'
import { InfoRow, InfoTable } from '@/components/common/InfoTable'
import { RadioGroup } from '@/components/common/RadioGroup'
import { PageBody } from '@/components/layout/PageBody'
import { LOCALES, useLocale } from '@/lib/locale'
import { useCurrentUser, useSwitchLocale } from '@/lib/session'

import { accountText } from './account-text'
import { PasswordCard } from './PasswordCard'
import { TwoStepCard } from './TwoStepCard'

/** Figma: CM-04 (10:21813). */
export function AccountSettings() {
  const locale = useLocale()
  const text = accountText(locale)
  const user = useCurrentUser()
  const switchLocale = useSwitchLocale()

  return (
    <PageBody narrow title={text.title}>
      <Card title={text.info.title}>
        <InfoTable>
          <InfoRow label={text.info.username}>
            <Text color="$title" overflowWrap="anywhere" typography="body600">
              {user?.username}
            </Text>
          </InfoRow>
          <InfoRow label={text.info.name}>
            <Text
              color={user?.name ? '$title' : '$caption'}
              overflowWrap="anywhere"
              typography={user?.name ? 'body600' : 'body'}
            >
              {user && (user.name || text.info.noName)}
            </Text>
          </InfoRow>
          <InfoRow label={text.info.role}>
            {user && (
              <Badge tone="primary">
                {text.info.roles[user.role] ?? user.role}
              </Badge>
            )}
          </InfoRow>
        </InfoTable>
      </Card>
      <PasswordCard text={text.password} username={user?.username} />
      <Card title={text.language.title}>
        <InfoTable>
          <InfoRow label={text.language.label}>
            <RadioGroup
              label={text.language.title}
              name="locale"
              onChange={switchLocale}
              options={LOCALES.map((item) => ({
                label: item.name,
                value: item.id,
              }))}
              value={locale}
            />
          </InfoRow>
        </InfoTable>
      </Card>
      <TwoStepCard text={text.twoStep} user={user} />
    </PageBody>
  )
}
