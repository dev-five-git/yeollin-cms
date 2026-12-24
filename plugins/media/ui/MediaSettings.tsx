'use client'

import { Box, Flex, Text, VStack } from '@devup-ui/react'
import { ArrowCounterClockwiseIcon } from '@phosphor-icons/react/dist/ssr/ArrowCounterClockwise'
import { WifiSlashIcon } from '@phosphor-icons/react/dist/ssr/WifiSlash'
import { useQuery, useQueryClient } from '@tanstack/react-query'
import { useState } from 'react'

import { BottomBar } from '@/components/common/BottomBar'
import { Button } from '@/components/common/Button'
import { Card } from '@/components/common/Card'
import { FieldError } from '@/components/common/Field'
import { FormRow, rowHelp } from '@/components/common/FormRow'
import { InfoTable } from '@/components/common/InfoTable'
import { LeaveGuard } from '@/components/common/LeaveGuard'
import { RadioGroup } from '@/components/common/RadioGroup'
import { Skeleton } from '@/components/common/Skeleton'
import { TextInput } from '@/components/common/TextField'
import { PageBody } from '@/components/layout/PageBody'
import { ListMessage } from '@/components/list/ListMessage'
import { MenuCard } from '@/components/settings/MenuCard'
import { savedNotice } from '@/components/settings/saved-notice'
import { useInMenu } from '@/components/settings/use-in-menu'
import type { FileKind } from '@/lib/files'
import { useLocale } from '@/lib/locale'
import { showToast } from '@/lib/toast'

import {
  mediaListKey,
  mediaRulesQuery,
  mediaSettingsQuery,
  MOST_MEGABYTES,
  saveMediaSettings,
} from './api'
import { settingsText } from './settings-text'

const KINDS = ['image', 'document'] as const satisfies FileKind[]

const inputId = (kind: FileKind) => `${kind}-megabytes`

/** What is on screen. The limits are text while someone types them. */
type Draft = Record<FileKind, string> & { alt: 'optional' | 'required' }

const fits = (kind: FileKind, value: string) =>
  /^\d+$/.test(value) &&
  Number(value) >= 1 &&
  Number(value) <= MOST_MEGABYTES[kind]

/** How large files may be, and whether images need a text. Figma: SY-02 (10:40302). */
export function MediaSettings() {
  const locale = useLocale()
  const text = settingsText(locale)
  const client = useQueryClient()
  const { data, error, refetch } = useQuery(mediaSettingsQuery)
  const inMenu = useInMenu('media')
  // Only what someone changed.
  const [changes, setChanges] = useState<Partial<Draft>>({})
  const [refused, setRefused] = useState<FileKind[]>([])
  const [saving, setSaving] = useState(false)

  const saved: Draft | undefined = data && {
    alt: data.altTextRequired ? 'required' : 'optional',
    document: String(data.maxDocumentMegabytes),
    image: String(data.maxUploadMegabytes),
  }
  const draft = saved && { ...saved, ...changes }
  const edited =
    draft &&
    (draft.alt !== saved.alt ||
      KINDS.some((kind) => draft[kind].trim() !== saved[kind]))

  const change = (next: Partial<Draft>) => setChanges({ ...changes, ...next })

  const save = async () => {
    if (!data || !draft || saving) return
    const wrong = KINDS.filter((kind) => !fits(kind, draft[kind].trim()))
    setRefused(wrong)
    if (wrong.length > 0) {
      showToast(text.check(wrong.length), 'error')
      document.getElementById(inputId(wrong[0]))?.focus()
      return
    }
    setSaving(true)
    try {
      const moved = await inMenu.save()
      const { others, settings } = await saveMediaSettings(data, {
        altTextRequired: draft.alt === 'required',
        maxDocumentMegabytes: Number(draft.document),
        maxUploadMegabytes: Number(draft.image),
      })
      client.setQueryData(mediaSettingsQuery.queryKey, settings)
      setChanges({})
      // The library tells the limits, and the editor asks for the text.
      void client.invalidateQueries({ queryKey: mediaListKey })
      void client.invalidateQueries({ queryKey: mediaRulesQuery.queryKey })
      showToast(savedNotice(locale, moved || others))
    } catch {
      showToast(text.saveFailed, 'error')
    }
    setSaving(false)
  }

  const saveButton = (
    <Button
      aria-busy={saving}
      disabled={!draft || saving}
      onClick={() => void save()}
    >
      {text.save}
    </Button>
  )

  return (
    <PageBody
      action={
        <Flex display={['none', 'flex']} flexShrink={0}>
          {saveButton}
        </Flex>
      }
      back={{ href: '/settings/plugins', label: text.back }}
      narrow
      title={text.title}
    >
      {(edited || inMenu.changed) && <LeaveGuard />}
      {draft && <MenuCard inMenu={inMenu} />}
      <Card>
        {error && !data ? (
          <ListMessage
            failed
            icon={<WifiSlashIcon size={24} />}
            title={text.failed}
          >
            <Button
              icon={<ArrowCounterClockwiseIcon aria-hidden="true" size={20} />}
              onClick={() => void refetch()}
              variant="secondary"
            >
              {text.retry}
            </Button>
          </ListMessage>
        ) : draft ? (
          <InfoTable>
            {KINDS.map((kind) => {
              const id = inputId(kind)
              const invalid = refused.includes(kind)
              return (
                <FormRow
                  key={kind}
                  help={text.limit(MOST_MEGABYTES[kind])}
                  id={id}
                  label={text[kind]}
                >
                  <VStack gap="4px">
                    <Flex alignItems="center" gap="8px">
                      <Box w="96px">
                        <TextInput
                          aria-describedby={
                            invalid ? `${rowHelp(id)} ${id}-error` : rowHelp(id)
                          }
                          autoComplete="off"
                          id={id}
                          inputMode="numeric"
                          invalid={invalid}
                          onChange={({ currentTarget }) => {
                            change({ [kind]: currentTarget.value })
                            setRefused(refused.filter((name) => name !== kind))
                          }}
                          onKeyDown={({ key, nativeEvent }) => {
                            if (key === 'Enter' && !nativeEvent.isComposing) {
                              void save()
                            }
                          }}
                          value={draft[kind]}
                        />
                      </Box>
                      <Text color="$text" typography="body">
                        MB
                      </Text>
                    </Flex>
                    {invalid && (
                      <FieldError id={id}>
                        {text.limitError(MOST_MEGABYTES[kind])}
                      </FieldError>
                    )}
                  </VStack>
                </FormRow>
              )
            })}
            <FormRow
              group="radios"
              help={text.altHelp}
              id="alt-text"
              label={text.alt}
            >
              <RadioGroup
                describedBy={rowHelp('alt-text')}
                label={text.alt}
                name="alt-text"
                onChange={(alt) => change({ alt })}
                options={[
                  { label: text.altRequired, value: 'required' },
                  { label: text.altOptional, value: 'optional' },
                ]}
                value={draft.alt}
              />
            </FormRow>
          </InfoTable>
        ) : (
          <Box h={['492px', '254px']}>
            <Skeleton height="100%" width="100%" />
          </Box>
        )}
      </Card>
      <BottomBar>{saveButton}</BottomBar>
    </PageBody>
  )
}
