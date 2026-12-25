'use client'

import { Box, Flex } from '@devup-ui/react'
import { useQuery, useQueryClient } from '@tanstack/react-query'
import { useEffect, useRef, useState } from 'react'

import { Card } from '@/components/common/Card'
import { FormRow, rowHelp } from '@/components/common/FormRow'
import { InfoTable } from '@/components/common/InfoTable'
import { TextInput } from '@/components/common/TextField'
import { pluginText } from '@/components/settings/plugin-text'
import { savedNotice } from '@/components/settings/saved-notice'
import { SettingsBody } from '@/components/settings/SettingsBody'
import { useLocale } from '@/lib/locale'
import { adminNameOf, siteNameOf, siteQuery } from '@/lib/site'
import { showToast } from '@/lib/toast'

import {
  type Background,
  BACKGROUNDS,
  type Logos,
  logosQuery,
  saveLogo,
  saveSiteSettings,
  siteSettingsQuery,
} from './api'
import { brandingText, MOST_ADMIN_NAME_LETTERS } from './branding-text'
import { mistakeOf } from './logo-file'
import { LogoField, type ShownLogo } from './LogoField'

const NAME = 'admin-name'

/** A chosen file with an address to show it, or `null` to go without a logo. */
type Choice = { file: File; url: string } | null
type Choices = Partial<Record<Background, Choice>>

const shownOf = (
  background: Background,
  logos: Logos | undefined,
  choice: Choice | undefined,
): ShownLogo | undefined => {
  if (choice) {
    const { file, url } = choice
    return { name: file.name, sizeBytes: file.size, url }
  }
  const saved = logos?.[background]
  if (choice === null || !saved) return undefined
  const { fileName, sizeBytes, url } = saved
  return { name: fileName, sizeBytes, url }
}

/** Name and logos of the admin. Figma: SI-02 (10:16269). */
export function Branding() {
  const locale = useLocale()
  const text = brandingText(locale)
  const client = useQueryClient()
  const settings = useQuery(siteSettingsQuery)
  const logos = useQuery(logosQuery)
  // The name that the header has as well.
  const site = useQuery(siteQuery).data
  // Nothing until someone changes something.
  const [name, setName] = useState<string>()
  const [choices, setChoices] = useState<Choices>({})
  const [errors, setErrors] = useState<Partial<Record<Background, string>>>({})
  const [saving, setSaving] = useState(false)
  const [sending, setSending] = useState<Background>()

  // Addresses of chosen files take up memory until they are given back.
  const urls = useRef<string[]>([])
  useEffect(() => () => urls.current.forEach(URL.revokeObjectURL), [])

  const { data } = settings
  const draft = name ?? data?.adminName ?? ''
  const renamed = data && draft.trim() !== data.adminName
  const changed = Boolean(renamed) || Object.keys(choices).length > 0

  const choose = async (background: Background, file: File) => {
    const mistake = await mistakeOf(file)
    setErrors((now) => ({
      ...now,
      [background]: mistake && text.mistakes[mistake](file.name),
    }))
    if (mistake) return
    const url = URL.createObjectURL(file)
    urls.current.push(url)
    setChoices((now) => ({ ...now, [background]: { file, url } }))
  }

  const remove = (background: Background) => {
    setErrors((now) => ({ ...now, [background]: undefined }))
    setChoices(({ [background]: _, ...others }) =>
      // A file that was only chosen is gone. One that is saved goes with the rest.
      logos.data?.[background] ? { ...others, [background]: null } : others,
    )
  }

  const save = async () => {
    const opened = logos.data
    if (saving || !data || !opened) return
    setSaving(true)
    try {
      for (const background of BACKGROUNDS) {
        const choice = choices[background]
        if (choice === undefined) continue
        setSending(background)
        client.setQueryData(
          logosQuery.queryKey,
          await saveLogo(background, choice?.file ?? null),
        )
        // It is saved, also if something after it fails.
        setChoices(({ [background]: _, ...others }) => others)
      }
      setSending(undefined)
      const { settings: saved } = await saveSiteSettings(data, {
        adminName: draft.trim(),
      })
      client.setQueryData(siteSettingsQuery.queryKey, saved)
      const latest = await client.fetchQuery({ ...logosQuery, staleTime: 0 })
      // Only what this page shows, and nobody changed here.
      const others =
        (!renamed && saved.adminName !== data.adminName) ||
        saved.name !== data.name ||
        BACKGROUNDS.some(
          (background) =>
            choices[background] === undefined &&
            latest[background]?.url !== opened[background]?.url,
        )
      setName(undefined)
      setErrors({})
      showToast(savedNotice(locale, others, text.saved))
    } catch {
      showToast(pluginText(locale).saveFailed, 'error')
    }
    // The header and the sign-in page show them.
    void client.invalidateQueries({ queryKey: siteQuery.queryKey })
    setSending(undefined)
    setSaving(false)
  }

  const shown = {
    dark: shownOf('dark', logos.data, choices.dark),
    light: shownOf('light', logos.data, choices.light),
  }
  const mark = data?.name[0] ?? { en: 'Y', ko: '열' }[locale]

  return (
    <SettingsBody
      changed={changed}
      failed={Boolean(
        (settings.error && !data) || (logos.error && !logos.data),
      )}
      inMenu
      onRetry={() => {
        void settings.refetch()
        void logos.refetch()
      }}
      onSave={() => void save()}
      ready={Boolean(data && logos.data)}
      saving={saving}
      title={text.title}
    >
      <Card>
        <InfoTable>
          <FormRow help={text.nameHelp} id={NAME} label={text.name}>
            <Box maxW="400px">
              <TextInput
                aria-describedby={rowHelp(NAME)}
                autoComplete="off"
                id={NAME}
                maxLength={MOST_ADMIN_NAME_LETTERS}
                onChange={({ currentTarget }) => setName(currentTarget.value)}
                onKeyDown={({ key, nativeEvent }) => {
                  if (key === 'Enter' && !nativeEvent.isComposing) void save()
                }}
                placeholder={adminNameOf(siteNameOf(site, locale), locale)}
                value={draft}
              />
            </Box>
          </FormRow>
          <FormRow
            group="files"
            help={text.logoHelp}
            id="logos"
            label={text.logo}
            top
          >
            <Flex flexWrap="wrap" gap="24px" maxW="718px">
              {BACKGROUNDS.map((background) => (
                <LogoField
                  key={background}
                  background={background}
                  busy={sending === background}
                  error={errors[background]}
                  logo={shown[background]}
                  mark={mark}
                  onChoose={(file) => void choose(background, file)}
                  onRemove={() => remove(background)}
                  other={shown[background === 'light' ? 'dark' : 'light']}
                  text={text}
                />
              ))}
            </Flex>
          </FormRow>
        </InfoTable>
      </Card>
    </SettingsBody>
  )
}
