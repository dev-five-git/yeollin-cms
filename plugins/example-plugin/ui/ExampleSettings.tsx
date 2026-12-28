'use client'

import { queryOptions, useQuery, useQueryClient } from '@tanstack/react-query'
import { useState } from 'react'

import { Card } from '@/components/common/Card'
import { FormRow, rowHelp } from '@/components/common/FormRow'
import { InfoTable } from '@/components/common/InfoTable'
import { Switch } from '@/components/common/Switch'
import { TextInput } from '@/components/common/TextField'
import { requestTo } from '@/components/entry/request'
import { MenuCard } from '@/components/settings/MenuCard'
import { savedNotice } from '@/components/settings/saved-notice'
import { SettingsBody } from '@/components/settings/SettingsBody'
import { useInMenu } from '@/components/settings/use-in-menu'
import { useLocale } from '@/lib/locale'
import { changedSettings, keptWhileEditing, saveSettings } from '@/lib/settings'
import { showToast } from '@/lib/toast'

import { exampleText } from './example-text'

interface Settings {
  homepageMessage: string
  maintenanceMode: boolean
}

const PATH = '/api/example-plugin/settings'
const MESSAGE = 'homepage-message'

const settingsQuery = queryOptions({
  ...keptWhileEditing,
  queryFn: () => requestTo(PATH)<Settings>(''),
  queryKey: ['example-settings'],
})

/**
 * Settings on a page of its own. Without `app/settings/page.tsx` the framework makes one
 * from the settings of the plugin.
 */
export function ExampleSettings() {
  const locale = useLocale()
  const text = exampleText(locale).settings
  const client = useQueryClient()
  const inMenu = useInMenu('example-plugin')
  const { data, error, refetch } = useQuery(settingsQuery)
  // Only what someone has changed here.
  const [changes, setChanges] = useState<Partial<Settings>>({})
  const [saving, setSaving] = useState(false)
  const now = data && { ...data, ...changes }
  const edited =
    data !== undefined && Object.keys(changedSettings(data, changes)).length > 0

  const save = async () => {
    if (!data || saving) return
    setSaving(true)
    try {
      const moved = await inMenu.save()
      const { others, settings } = await saveSettings(PATH, data, changes)
      client.setQueryData(settingsQuery.queryKey, settings)
      setChanges({})
      // Says so if someone else has changed something in the meantime.
      showToast(savedNotice(locale, moved || others))
    } catch {
      showToast(text.saveFailed, 'error')
    }
    setSaving(false)
  }

  return (
    <SettingsBody
      changed={inMenu.changed || edited}
      failed={Boolean((error && !data) || inMenu.error)}
      onRetry={() => {
        void refetch()
        void inMenu.refetch()
      }}
      onSave={() => void save()}
      ready={Boolean(data)}
      saving={saving}
      title={text.title}
    >
      <MenuCard inMenu={inMenu} />
      <Card>
        <InfoTable>
          <FormRow help={text.messageHelp} id={MESSAGE} label={text.message}>
            <TextInput
              aria-describedby={rowHelp(MESSAGE)}
              id={MESSAGE}
              onChange={({ currentTarget }) =>
                setChanges({ ...changes, homepageMessage: currentTarget.value })
              }
              value={now?.homepageMessage ?? ''}
            />
          </FormRow>
          <FormRow group="switch" id="maintenance" label={text.maintenance}>
            <Switch
              checked={Boolean(now?.maintenanceMode)}
              label={text.maintenance}
              onChange={(maintenanceMode) =>
                setChanges({ ...changes, maintenanceMode })
              }
            >
              {now?.maintenanceMode ? text.on : text.off}
            </Switch>
          </FormRow>
        </InfoTable>
      </Card>
    </SettingsBody>
  )
}
