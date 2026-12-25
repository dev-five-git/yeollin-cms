'use client'

import { Box, Text, VStack } from '@devup-ui/react'
import { useQuery, useQueryClient } from '@tanstack/react-query'
import { useState } from 'react'
import { flushSync } from 'react-dom'

import { Card } from '@/components/common/Card'
import { FormRow } from '@/components/common/FormRow'
import { InfoTable } from '@/components/common/InfoTable'
import { SelectField } from '@/components/common/SelectField'
import { LanguageTabs } from '@/components/content/LanguageTabs'
import { MenuCard } from '@/components/settings/MenuCard'
import { pluginText } from '@/components/settings/plugin-text'
import { savedNotice } from '@/components/settings/saved-notice'
import { SettingsBody } from '@/components/settings/SettingsBody'
import { useInMenu } from '@/components/settings/use-in-menu'
import { nativeName } from '@/lib/content-edit'
import { useLocale } from '@/lib/locale'
import { changedSettings } from '@/lib/settings'
import { timeZoneOptions } from '@/lib/setup'
import { siteQuery } from '@/lib/site'
import { showToast } from '@/lib/toast'

import { saveSiteSettings, siteSettingsQuery } from './api'
import { basicInfoText } from './basic-info-text'
import { InfoField } from './InfoField'
import {
  BLANK_CONTACT,
  BLANK_TEXTS,
  codesOf,
  type ContactName,
  type Mistake,
  mistakesOf,
  MOST_LETTERS,
  SHOWN_LETTERS,
  type SiteContact,
  type SiteTexts,
  standIns,
  type TextName,
} from './site-info'

/** What someone changed, in whatever language. */
interface Edits {
  contact: Partial<SiteContact>
  texts: Record<string, Partial<SiteTexts>>
  timeZone?: string
}

const NONE: Edits = { contact: {}, texts: {} }

const fieldId = (name: ContactName | TextName) => `site-${name}`

const trimmed = <T extends Record<string, string>>(texts: T) =>
  Object.fromEntries(
    Object.entries(texts).map(([name, text]) => [name, text.trim()]),
  ) as T

/** What the site says about itself. Figma: SI-01 (10:36363). */
export function BasicInfo() {
  const locale = useLocale()
  const text = basicInfoText(locale)
  const words = pluginText(locale)
  const client = useQueryClient()
  const inMenu = useInMenu('site')
  const { data, error, refetch } = useQuery(siteSettingsQuery)
  const [edits, setEdits] = useState(NONE)
  const [tab, setTab] = useState<string>()
  const [mistakes, setMistakes] = useState<Mistake[]>([])
  const [saving, setSaving] = useState(false)

  const owner = data?.defaultLocale ?? 'ko'
  const codes = data ? codesOf(data) : [owner]
  const shown = tab && codes.includes(tab) ? tab : owner
  const isOwner = shown === owner

  // Only what this page shows, so that nothing else counts as a change.
  const opened = data && {
    contact: data.contact,
    texts: data.texts,
    timeZone: data.timeZone,
  }
  const draft = {
    contact: { ...BLANK_CONTACT, ...data?.contact, ...edits.contact },
    texts: Object.fromEntries(
      Object.entries(data?.texts ?? {}).map(([code, texts]) => [
        code,
        { ...texts, ...edits.texts[code] },
      ]),
    ),
    timeZone: edits.timeZone ?? data?.timeZone ?? '',
  }
  const now = {
    contact: trimmed(draft.contact),
    texts: Object.fromEntries(
      Object.entries(draft.texts).map(([code, texts]) => [
        code,
        trimmed(texts),
      ]),
    ),
    timeZone: draft.timeZone,
  }
  const edited = opened && Object.keys(changedSettings(opened, now)).length > 0

  const forget = (name: string) =>
    setMistakes((others) => others.filter((other) => other !== name))
  const write = (name: TextName, value: string) => {
    setEdits(({ texts, ...others }) => ({
      ...others,
      texts: { ...texts, [shown]: { ...texts[shown], [name]: value } },
    }))
    if (isOwner) forget(name)
  }
  const reach = (name: ContactName, value: string) => {
    setEdits(({ contact, ...others }) => ({
      ...others,
      contact: { ...contact, [name]: value },
    }))
    forget(name)
  }

  const save = async () => {
    if (saving || !opened) return
    const found = mistakesOf(now.texts[owner].name, now.contact)
    if (found.length > 0) {
      // Everything that can be wrong is in the default language.
      flushSync(() => {
        setTab(owner)
        setMistakes(found)
      })
      showToast(words.check(found.length), 'error')
      document.getElementById(fieldId(found[0]))?.focus()
      return
    }
    setSaving(true)
    try {
      const moved = await inMenu.save()
      const { others, settings } = await saveSiteSettings(opened, now)
      client.setQueryData(siteSettingsQuery.queryKey, settings)
      // The header has the name, and every date its time zone.
      void client.invalidateQueries({ queryKey: siteQuery.queryKey })
      setEdits(NONE)
      showToast(savedNotice(locale, moved || others))
    } catch {
      showToast(words.saveFailed, 'error')
    }
    setSaving(false)
  }

  const own = draft.texts[shown] ?? BLANK_TEXTS
  const instead = standIns(draft.texts, shown, owner)
  const mistakeIn = (name: string) => {
    const mistake = mistakes.find((other) => other === name)
    return mistake && text.mistakes[mistake]
  }
  const textField = (name: TextName, help?: string) => {
    const most = name in SHOWN_LETTERS && SHOWN_LETTERS[name as 'searchTitle']
    // As the server counts them.
    const letters = [...own[name].trim()].length
    const over = most !== false && letters > most
    return (
      <InfoField
        count={
          most === false
            ? undefined
            : {
                over,
                text: [
                  text.count(letters, most),
                  ...(over ? [text.cut] : []),
                ].join(' · '),
              }
        }
        error={isOwner ? mistakeIn(name) : undefined}
        help={help}
        id={fieldId(name)}
        label={text.labels[name]}
        most={MOST_LETTERS[name]}
        onChange={(value) => write(name, value)}
        onEnter={() => void save()}
        placeholder={
          instead[name] || (name === 'name' ? text.enter : undefined)
        }
        several={name === 'note' || name === 'searchDescription'}
        value={own[name]}
      />
    )
  }
  const contactField = (name: ContactName, help?: string) => (
    <InfoField
      error={mistakeIn(name)}
      help={help}
      id={fieldId(name)}
      label={text.labels[name]}
      most={MOST_LETTERS[name]}
      onChange={(value) => reach(name, value)}
      onEnter={() => void save()}
      value={draft.contact[name]}
    />
  )
  const zones = timeZoneOptions(locale)

  return (
    <SettingsBody
      changed={Boolean(edited) || inMenu.changed}
      failed={Boolean((error && !data) || inMenu.error)}
      inMenu
      onRetry={() => {
        void refetch()
        void inMenu.refetch()
      }}
      onSave={() => void save()}
      ready={Boolean(data) && inMenu.shown !== undefined}
      saving={saving}
      title={text.title}
    >
      {codes.length > 1 && (
        <VStack gap="12px">
          <LanguageTabs
            label={text.languages}
            onChange={setTab}
            tabs={codes.map((code) => ({ locale: code }))}
            value={shown}
          />
          {!isOwner && (
            <Text color="$caption" typography="caption" wordBreak="keep-all">
              {text.standIn(nativeName(owner))}
            </Text>
          )}
        </VStack>
      )}
      <Card title={text.site}>
        <InfoTable>
          {textField('name', text.help.name)}
          {isOwner && (
            <FormRow help={text.zoneHelp} id="time-zone" label={text.zone}>
              <Box w={['100%', '280px']}>
                <SelectField
                  hideLabel
                  id="time-zone"
                  label={text.zone}
                  onChange={(timeZone) => setEdits({ ...edits, timeZone })}
                  options={
                    // The server takes every zone, also those not offered here.
                    zones.some(({ value }) => value === draft.timeZone)
                      ? zones
                      : [
                          { label: draft.timeZone, value: draft.timeZone },
                          ...zones,
                        ]
                  }
                  value={draft.timeZone}
                />
              </Box>
            </FormRow>
          )}
        </InfoTable>
      </Card>
      {isOwner && (
        <Card description={text.contactNote} title={text.contact}>
          <InfoTable>
            {contactField('phone')}
            {contactField('fax')}
            {contactField('email')}
          </InfoTable>
        </Card>
      )}
      <Card description={text.footerNote} title={text.footer}>
        <InfoTable>
          {textField('organization')}
          {textField('representative')}
          {isOwner &&
            contactField('registrationNumber', text.help.registrationNumber)}
          {textField('address')}
          {textField('copyright')}
          {textField('note', text.help.note)}
        </InfoTable>
      </Card>
      <Card title={text.search}>
        <InfoTable>
          {textField(
            'searchTitle',
            isOwner ? text.help.searchTitleOfOwner : text.help.searchTitle,
          )}
          {textField('searchDescription', text.help.searchDescription)}
        </InfoTable>
      </Card>
      {isOwner && <MenuCard inMenu={inMenu} />}
    </SettingsBody>
  )
}
