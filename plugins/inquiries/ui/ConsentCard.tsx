import { Box } from '@devup-ui/react'
import type { ReactNode } from 'react'

import { Alert } from '@/components/common/Alert'
import { Card } from '@/components/common/Card'
import { FieldError } from '@/components/common/Field'
import { FormRow, rowHelp } from '@/components/common/FormRow'
import { InfoTable } from '@/components/common/InfoTable'
import { TextArea } from '@/components/common/TextArea'
import { TextInput } from '@/components/common/TextField'
import { LanguageTabs } from '@/components/content/LanguageTabs'
import { contentText } from '@/components/content/list-words'
import { usePlugins } from '@/components/layout/build-context'
import type { LanguageState } from '@/lib/content'
import { useLocale } from '@/lib/locale'

import { type Consent, MOST } from './settings-api'
import type { SettingsText } from './settings-text'

export const LABEL = 'consent-label'
export const DETAILS = 'consent-details'

/** How far a language is. */
export const consentState = ({ details, label }: Consent): LanguageState => {
  const written = [details, label].filter((part) => part.trim()).length
  return (['missing', 'draft', 'complete'] as const)[written]
}

/** What visitors agree to, in every language of the site. Figma: 292:168453 and 292:169149. */
export function ConsentCard({
  consent,
  errors,
  first,
  months,
  note,
  onChange,
  onOpen,
  tab,
  tabs,
  text: { consent: text },
}: {
  consent: Consent
  errors: { details?: string; label?: string }
  /** Shown while the language is empty. */
  first?: Consent
  /** How long inquiries stay once they are done. Nothing if until someone deletes them. */
  months: number | null
  /** What visitors see while the language is empty. */
  note?: ReactNode
  onChange: (next: Partial<Consent>) => void
  onOpen: (language: string) => void
  tab: string
  tabs: { locale: string; state: LanguageState }[]
  text: SettingsText
}) {
  const { states } = contentText(useLocale(), '')
  const chosen = usePlugins().some(({ chooses_periods }) => chooses_periods)
  return (
    <Card description={text.help} title={text.title}>
      {months === null && (
        <Alert
          description={text.endless[chosen ? 'chosen' : 'own']}
          title={text.endless.title}
          tone="warning"
        />
      )}
      {tabs.length > 1 && (
        <LanguageTabs
          label={text.languages}
          onChange={onOpen}
          states={states}
          tabs={tabs}
          value={tab}
        />
      )}
      <InfoTable>
        <FormRow id={LABEL} label={text.label} roomy>
          <Box maxW="480px" w="100%">
            <TextInput
              aria-describedby={errors.label && `${LABEL}-error`}
              autoComplete="off"
              id={LABEL}
              invalid={Boolean(errors.label)}
              maxLength={MOST.label}
              onChange={({ currentTarget }) =>
                onChange({ label: currentTarget.value })
              }
              placeholder={first?.label}
              value={consent.label}
            />
          </Box>
          {errors.label && <FieldError id={LABEL}>{errors.label}</FieldError>}
        </FormRow>
        <FormRow
          help={[
            text.detailsHelp,
            months !== null && text.period(months, chosen),
          ]
            .filter(Boolean)
            .join(' ')}
          id={DETAILS}
          label={text.details}
        >
          <TextArea
            describedBy={[
              rowHelp(DETAILS),
              errors.details && `${DETAILS}-error`,
            ]
              .filter(Boolean)
              .join(' ')}
            error={errors.details}
            height="120px"
            hideLabel
            id={DETAILS}
            label={text.details}
            maxLength={MOST.details}
            onChange={(details) => onChange({ details })}
            value={consent.details}
          />
          {note}
        </FormRow>
      </InfoTable>
    </Card>
  )
}
