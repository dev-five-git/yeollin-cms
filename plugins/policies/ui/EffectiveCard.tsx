import { Box, Text, VStack } from '@devup-ui/react'

import { Alert } from '@/components/common/Alert'
import { DayField } from '@/components/common/DayField'
import { FieldError } from '@/components/common/Field'
import { SideCard } from '@/components/content/SideCard'
import type { SharedProps } from '@/components/entry/EntryEditor'
import { useLocale } from '@/lib/locale'
import { parts as consents } from '@/plugin-parts/consent'

import type { PoliciesText } from './policies-text'

const [consent] = Object.values(consents)

export interface Shared {
  /** Whether people have to agree again, where a plugin asks them. */
  asksAgain: boolean
  /** Such as 2026-11-15. Empty for a draft. */
  effectiveOn: string
}

/** From which day on a version counts. Figma: 10:36855 and 263:111748. */
export function EffectiveCard({
  consentOf,
  errors,
  help,
  onChange,
  saved,
  text,
  today,
  values: { asksAgain, effectiveOn },
}: SharedProps<Shared> & {
  /** ID of the kind, if people can have agreed to an earlier version. */
  consentOf?: string
  /** Why it cannot change here. */
  help?: string
  /** What the server has. */
  saved: string
  text: PoliciesText
  /** At the site. */
  today: string
}) {
  const locale = useLocale()
  const words = text.effective
  const note =
    !onChange || effectiveOn === saved || errors.effectiveOn
      ? undefined
      : !effectiveOn
        ? words.cleared
        : effectiveOn <= today
          ? words.now
          : saved
            ? undefined
            : words.planned
  return (
    <SideCard help={help} title={words.title}>
      <VStack gap="8px" id="policy-effectiveOn">
        <VStack>
          <Text color="$title" typography="body600">
            {words.label}
          </Text>
          {onChange && (
            <Text color="$caption" typography="caption" wordBreak="keep-all">
              {words.help}
            </Text>
          )}
        </VStack>
        <DayField
          disabled={!onChange}
          empty={words.empty}
          invalid={Boolean(errors.effectiveOn)}
          label={words.label}
          locale={locale}
          onChange={(day) => onChange?.({ effectiveOn: day })}
          tooEarly={words.tooEarly}
          value={effectiveOn}
        />
        {errors.effectiveOn && (
          <FieldError id="policy-effectiveOn">{errors.effectiveOn}</FieldError>
        )}
        {/* Always there, so that screen readers tell what comes into it. */}
        <Box aria-live="polite" selectors={{ '&:empty': { mb: '-8px' } }}>
          {note && (
            <Alert
              title={note}
              tone={note === words.now ? 'warning' : 'info'}
            />
          )}
        </Box>
      </VStack>
      {consent && consentOf && (
        <consent.VersionField
          asksAgain={asksAgain}
          kind={consentOf}
          onChange={onChange && ((again) => onChange({ asksAgain: again }))}
        />
      )}
    </SideCard>
  )
}
