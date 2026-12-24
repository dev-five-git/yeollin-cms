'use client'

import { useState } from 'react'

import { useLocale } from '@/lib/locale'
import { showToast } from '@/lib/toast'

import { MenuCard } from './MenuCard'
import { pluginText } from './plugin-text'
import { savedNotice } from './saved-notice'
import { SettingsBody } from './SettingsBody'
import { useInMenu } from './use-in-menu'

/** Settings of a plugin that has nothing to set but its place in the menu. */
export function MenuSettings({
  plugin,
  title,
  titleKo,
}: {
  plugin: string
  title: string
  titleKo: string
}) {
  const locale = useLocale()
  const text = pluginText(locale)
  const inMenu = useInMenu(plugin)
  const [saving, setSaving] = useState(false)

  const save = async () => {
    if (saving) return
    setSaving(true)
    try {
      showToast(savedNotice(locale, await inMenu.save()))
    } catch {
      showToast(text.saveFailed, 'error')
    }
    setSaving(false)
  }

  return (
    <SettingsBody
      changed={inMenu.changed}
      failed={Boolean(inMenu.error)}
      onRetry={() => void inMenu.refetch()}
      onSave={() => void save()}
      ready={inMenu.shown !== undefined}
      saving={saving}
      title={text.settingsOf(locale === 'ko' ? titleKo : title)}
    >
      <MenuCard inMenu={inMenu} />
    </SettingsBody>
  )
}
