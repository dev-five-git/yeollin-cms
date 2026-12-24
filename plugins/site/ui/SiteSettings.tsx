'use client'

import { Box } from '@devup-ui/react'
import { useQuery, useQueryClient } from '@tanstack/react-query'
import { useState } from 'react'

import { Card } from '@/components/common/Card'
import { FieldError } from '@/components/common/Field'
import { FormRow, rowHelp } from '@/components/common/FormRow'
import { InfoTable } from '@/components/common/InfoTable'
import { SelectField } from '@/components/common/SelectField'
import { TextInput } from '@/components/common/TextField'
import { MenuCard } from '@/components/settings/MenuCard'
import { pluginText } from '@/components/settings/plugin-text'
import { savedNotice } from '@/components/settings/saved-notice'
import { SettingsBody } from '@/components/settings/SettingsBody'
import { useInMenu } from '@/components/settings/use-in-menu'
import { useLocale } from '@/lib/locale'
import { timeZoneOptions } from '@/lib/setup'
import { siteQuery } from '@/lib/site'
import { showToast } from '@/lib/toast'

import { saveSiteSettings, siteSettingsQuery } from './api'
import { MOST_NAME_LETTERS, siteText } from './site-text'

const NAME = 'site-name'

/** Name and time zone. The language screen has the rest. Figma: SY-02 (238:67136). */
export function SiteSettings() {
  const locale = useLocale()
  const text = siteText(locale)
  const words = pluginText(locale)
  const client = useQueryClient()
  const inMenu = useInMenu('site')
  const { data, error, refetch } = useQuery(siteSettingsQuery)
  // Only what someone changed.
  const [changes, setChanges] = useState<{ name?: string; timeZone?: string }>(
    {},
  )
  const [refused, setRefused] = useState(false)
  const [saving, setSaving] = useState(false)

  const draft = { name: '', timeZone: '', ...data, ...changes }
  const edited =
    data &&
    (draft.name.trim() !== data.name || draft.timeZone !== data.timeZone)
  const zones = timeZoneOptions(locale)

  const save = async () => {
    if (saving || !data) return
    if (!draft.name.trim()) {
      setRefused(true)
      showToast(words.check(1), 'error')
      document.getElementById(NAME)?.focus()
      return
    }
    setSaving(true)
    try {
      const moved = await inMenu.save()
      const { others, settings } = await saveSiteSettings(data, {
        name: draft.name.trim(),
        timeZone: draft.timeZone,
      })
      client.setQueryData(siteSettingsQuery.queryKey, settings)
      // The header has the name, and every date its time zone.
      void client.invalidateQueries({ queryKey: siteQuery.queryKey })
      setChanges({})
      showToast(savedNotice(locale, moved || others))
    } catch {
      showToast(words.saveFailed, 'error')
    }
    setSaving(false)
  }

  return (
    <SettingsBody
      changed={Boolean(edited) || inMenu.changed}
      failed={Boolean((error && !data) || inMenu.error)}
      onRetry={() => {
        void refetch()
        void inMenu.refetch()
      }}
      onSave={() => void save()}
      ready={Boolean(data) && inMenu.shown !== undefined}
      saving={saving}
      title={text.title}
    >
      <MenuCard inMenu={inMenu} />
      <Card>
        <InfoTable>
          <FormRow help={text.nameHelp} id={NAME} label={text.name}>
            <Box maxW="400px">
              <TextInput
                aria-describedby={
                  refused ? `${rowHelp(NAME)} ${NAME}-error` : rowHelp(NAME)
                }
                autoComplete="off"
                id={NAME}
                invalid={refused}
                maxLength={MOST_NAME_LETTERS}
                onChange={({ currentTarget }) => {
                  setChanges({ ...changes, name: currentTarget.value })
                  setRefused(false)
                }}
                onKeyDown={({ key, nativeEvent }) => {
                  if (key === 'Enter' && !nativeEvent.isComposing) void save()
                }}
                value={draft.name}
              />
            </Box>
            {refused && <FieldError id={NAME}>{text.nameMissing}</FieldError>}
          </FormRow>
          <FormRow help={text.zoneHelp} id="time-zone" label={text.zone}>
            <Box w={['100%', '280px']}>
              <SelectField
                hideLabel
                id="time-zone"
                label={text.zone}
                onChange={(timeZone) => setChanges({ ...changes, timeZone })}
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
        </InfoTable>
      </Card>
    </SettingsBody>
  )
}
