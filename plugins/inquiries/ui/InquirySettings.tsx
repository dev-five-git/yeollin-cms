'use client'

import { Text } from '@devup-ui/react'
import { useQuery, useQueryClient } from '@tanstack/react-query'
import { useState } from 'react'
import { flushSync } from 'react-dom'

import { Alert } from '@/components/common/Alert'
import { Card } from '@/components/common/Card'
import { FormRow, rowHelp } from '@/components/common/FormRow'
import { InfoTable } from '@/components/common/InfoTable'
import { TextArea } from '@/components/common/TextArea'
import { MenuCard } from '@/components/settings/MenuCard'
import { savedNotice } from '@/components/settings/saved-notice'
import { SettingsBody } from '@/components/settings/SettingsBody'
import { useInMenu } from '@/components/settings/use-in-menu'
import { addressesIn, isEmail } from '@/lib/email'
import { useLocale } from '@/lib/locale'
import { mailStateQuery } from '@/lib/mail-state'
import { saveSettings } from '@/lib/settings'
import { siteLanguagesQuery } from '@/lib/site'
import { dismissError, showToast } from '@/lib/toast'

import { ConsentCard, consentState, DETAILS, LABEL } from './ConsentCard'
import {
  type Consent,
  firstConsentsQuery,
  MOST,
  type Settings,
  SETTINGS_PATH,
  settingsQuery,
} from './settings-api'
import { settingsText } from './settings-text'

const NOTIFY = 'inquiry-notify'
const EMPTY: Consent = { details: '', label: '' }

interface Errors {
  details?: string
  label?: string
  notify?: string
}

const same = (one: Consent, other: Consent) =>
  one.label === other.label && one.details === other.details

/** Who hears of new inquiries, and what people agree to. Figma: EN-15 (292:168453). */
export function InquirySettings() {
  const locale = useLocale()
  const text = settingsText(locale)
  const client = useQueryClient()
  const inMenu = useInMenu('inquiries')
  const settings = useQuery(settingsQuery)
  const texts = useQuery(firstConsentsQuery)
  const languages = useQuery(siteLanguagesQuery)
  const mail = useQuery(mailStateQuery).data
  /** The settings that the changes were made to, whatever others save since. */
  const [edit, setEdit] = useState<{
    consents: Record<string, Consent>
    notify?: string
    opened: Settings
  } | null>(null)
  const [openTab, setOpenTab] = useState<string>()
  const [errors, setErrors] = useState<Errors>({})
  const [saving, setSaving] = useState(false)

  const saved = edit?.opened ?? settings.data
  const { first = {}, months = null } = texts.data ?? {}
  const [owner = ''] = languages.data ?? []
  const tab = openTab ?? owner
  /** As the page began. The default language always has a text, also if nobody wrote one. */
  const begun = (code: string) =>
    saved?.consents[code] ?? (code === owner ? first[code] : undefined) ?? EMPTY
  const consentOf = (code: string) => edit?.consents[code] ?? begun(code)
  /** Only what is another text. The first one goes on to follow the period. */
  const rewritten = Object.fromEntries(
    Object.entries(edit?.consents ?? {}).filter(
      ([code, own]) => !same(own, begun(code)),
    ),
  )
  const notify = edit?.notify ?? saved?.notify.join('\n') ?? ''
  const changed =
    inMenu.changed ||
    Object.keys(rewritten).length > 0 ||
    (saved !== undefined &&
      addressesIn(notify).join('\n') !== saved.notify.join('\n'))

  const change = (next: {
    consents?: Record<string, Consent>
    notify?: string
  }) => {
    if (!saved) return
    setEdit({
      consents: { ...edit?.consents, ...next.consents },
      notify: next.notify ?? edit?.notify,
      opened: saved,
    })
  }

  /** Shows what is wrong, and whether something is. */
  const refuse = () => {
    const addresses = addressesIn(notify)
    const wrong = addresses.find((address) => !isEmail(address))
    const { details, label } = consentOf(owner)
    const found: Errors = {
      ...(wrong !== undefined
        ? { notify: text.notify.format(wrong) }
        : addresses.length > MOST.addresses && { notify: text.notify.tooMany }),
      ...(!label.trim() && { label: text.consent.labelMissing }),
      ...(!details.trim() && { details: text.consent.detailsMissing }),
    }
    const place = found.notify
      ? NOTIFY
      : found.label
        ? LABEL
        : found.details && DETAILS
    // The field may be in another tab.
    flushSync(() => {
      setErrors(found)
      if (found.label || found.details) setOpenTab(owner)
    })
    if (!place) {
      dismissError()
      return false
    }
    showToast(text.refused, 'error')
    document.getElementById(place)?.focus()
    return true
  }

  const save = async () => {
    if (!saved || saving || refuse()) return
    setSaving(true)
    try {
      const { others, settings: after } = await saveSettings<Settings>(
        SETTINGS_PATH,
        saved,
        {
          consents: { ...saved.consents, ...rewritten },
          notify: addressesIn(notify),
        },
      )
      client.setQueryData(settingsQuery.queryKey, after)
      // What someone changed in the meantime is not saved yet.
      setEdit((now) => (now === edit ? null : now))
      const menuMoved = await inMenu.save()
      showToast(savedNotice(locale, others || menuMoved))
    } catch {
      showToast(text.saveFailed, 'error')
    }
    setSaving(false)
  }

  const ready = Boolean(saved && texts.data && languages.data)
  const queries = [settings, texts, languages]
  /** Of the default language, once it is not the first one anymore. */
  const isOwn = Boolean(saved?.consents[owner] ?? rewritten[owner])
  const state = consentState(consentOf(tab))
  // Everyone else reads the first text in English.
  const firstIn = tab.startsWith('ko') ? 'ko' : 'en'
  const off = mail === 'notSetUp' || mail === 'needsPassword' ? mail : undefined
  return (
    <SettingsBody
      changed={changed}
      failed={
        queries.some(({ data, error }) => error && !data) ||
        Boolean(inMenu.error)
      }
      onRetry={() => {
        for (const { refetch } of queries) void refetch()
        void inMenu.refetch()
      }}
      onSave={() => void save()}
      ready={ready}
      saving={saving}
      title={text.title}
    >
      <MenuCard inMenu={inMenu} />
      <Card title={text.notify.title}>
        <InfoTable>
          <FormRow
            help={text.notify.help}
            id={NOTIFY}
            label={text.notify.label}
          >
            <TextArea
              describedBy={[rowHelp(NOTIFY), errors.notify && `${NOTIFY}-error`]
                .filter(Boolean)
                .join(' ')}
              error={errors.notify}
              hideLabel
              id={NOTIFY}
              label={text.notify.label}
              onChange={(value) => {
                setErrors({ ...errors, notify: undefined })
                change({ notify: value })
              }}
              value={notify}
            />
            {off && (
              <Alert
                description={text.notify[off].text}
                title={text.notify[off].title}
                tone="warning"
              />
            )}
          </FormRow>
        </InfoTable>
      </Card>
      <ConsentCard
        consent={consentOf(tab)}
        errors={tab === owner ? errors : {}}
        first={tab === owner ? undefined : first[tab]}
        months={months}
        note={
          tab !== owner && (
            <Text color="$caption" typography="caption" wordBreak="keep-all">
              {text.consent.until(
                isOwn ? owner : firstIn,
                !isOwn,
                state === 'draft',
              )}
            </Text>
          )
        }
        onChange={(next) => {
          setErrors({ notify: errors.notify })
          change({ consents: { [tab]: { ...consentOf(tab), ...next } } })
        }}
        onOpen={setOpenTab}
        tab={tab}
        tabs={(languages.data ?? []).map((code) => ({
          locale: code,
          state: consentState(consentOf(code)),
        }))}
        text={text}
      />
    </SettingsBody>
  )
}
