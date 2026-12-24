'use client'

import { Box } from '@devup-ui/react'
import { queryOptions, useQuery, useQueryClient } from '@tanstack/react-query'
import { useState } from 'react'

import { Card } from '@/components/common/Card'
import { FieldError } from '@/components/common/Field'
import { FormRow, rowHelp } from '@/components/common/FormRow'
import { InfoTable } from '@/components/common/InfoTable'
import { SelectField } from '@/components/common/SelectField'
import { Switch } from '@/components/common/Switch'
import { TextInput } from '@/components/common/TextField'
import { useLocale } from '@/lib/locale'
import { changedSettings } from '@/lib/settings'
import { showToast } from '@/lib/toast'

import { MenuCard } from './MenuCard'
import { pluginText } from './plugin-text'
import { SettingsBody } from './SettingsBody'
import { useInMenu } from './use-in-menu'

export interface SettingsSchema {
  description?: string
  enum?: Array<string | number>
  maximum?: number
  minimum?: number
  properties?: Record<string, SettingsSchema>
  title?: string
  type?: string
}

type Values = Record<string, unknown>

const isNumber = ({ type }: SettingsSchema) =>
  type === 'integer' || type === 'number'

/** The largest number of a type is not a limit that anyone chose. */
const limits = ({ maximum, minimum }: SettingsSchema) =>
  minimum !== undefined && maximum !== undefined && maximum < 1_000_000
    ? ([minimum, maximum] as const)
    : undefined

function fits(field: SettingsSchema, value: unknown) {
  if (!isNumber(field)) return true
  const number = Number(value)
  if (String(value).trim() === '' || Number.isNaN(number)) return false
  if (field.type === 'integer' && !Number.isInteger(number)) return false
  const [least, most] = limits(field) ?? [-Infinity, Infinity]
  return number >= least && number <= most
}

const labelOf = (name: string, { title }: SettingsSchema) =>
  title ??
  name
    .replace(/([a-z0-9])([A-Z])/g, '$1 $2')
    .replaceAll('_', ' ')
    .toLowerCase()
    .replace(/^./, (letter) => letter.toUpperCase())

const settingsQuery = (apiPath: string) =>
  queryOptions({
    queryFn: async (): Promise<Values> => {
      const response = await fetch(apiPath)
      if (!response.ok) throw new Error(`settings answered ${response.status}`)
      return response.json()
    },
    queryKey: ['plugin-settings', apiPath],
  })

/** Settings made from what a plugin declares, one row each. Figma: SY-02 (10:40302). */
export function PluginSettingsForm({
  apiPath,
  plugin,
  schema,
  title,
  titleKo,
}: {
  apiPath: string
  plugin: string
  schema: SettingsSchema
  title: string
  titleKo: string
}) {
  const locale = useLocale()
  const text = pluginText(locale)
  const client = useQueryClient()
  const inMenu = useInMenu(plugin)
  const query = settingsQuery(apiPath)
  const { data, error, refetch } = useQuery(query)
  // Only what someone changed. Numbers are text while someone types them.
  const [changes, setChanges] = useState<Values>({})
  const [refused, setRefused] = useState<string[]>([])
  const [saving, setSaving] = useState(false)

  // Lists have pages of their own.
  const fields = Object.entries(schema.properties ?? {}).filter(
    ([, { type }]) => type !== 'array' && type !== 'object',
  )
  const draft: Values = { ...data, ...changes }
  const edited = fields.some(
    ([name]) => data && String(draft[name]) !== String(data[name]),
  )
  const change = (name: string, value: unknown) => {
    setChanges({ ...changes, [name]: value })
    setRefused(refused.filter((other) => other !== name))
  }

  const save = async () => {
    if (saving || !data) return
    const wrong = fields
      .filter(([name, field]) => !fits(field, draft[name]))
      .map(([name]) => name)
    setRefused(wrong)
    if (wrong.length > 0) {
      showToast(text.check(wrong.length), 'error')
      document.getElementById(`setting-${wrong[0]}`)?.focus()
      return
    }
    setSaving(true)
    try {
      await inMenu.save()
      if (edited) {
        const now = Object.fromEntries(
          fields.map(([name, field]) => [
            name,
            isNumber(field) ? Number(draft[name]) : draft[name],
          ]),
        )
        const response = await fetch(apiPath, {
          // What someone else changed in the meantime stays.
          body: JSON.stringify(changedSettings(data, now)),
          headers: { 'Content-Type': 'application/json' },
          method: 'PATCH',
        })
        if (!response.ok)
          throw new Error(`settings answered ${response.status}`)
        client.setQueryData(query.queryKey, await response.json())
      }
      setChanges({})
      showToast(text.saved)
    } catch {
      showToast(text.saveFailed, 'error')
    }
    setSaving(false)
  }

  return (
    <SettingsBody
      changed={edited || inMenu.changed}
      failed={Boolean((error && !data) || inMenu.error)}
      onRetry={() => {
        void refetch()
        void inMenu.refetch()
      }}
      onSave={() => void save()}
      ready={Boolean(data) && inMenu.shown !== undefined}
      saving={saving}
      title={text.settingsOf(locale === 'ko' ? titleKo : title)}
    >
      <MenuCard inMenu={inMenu} />
      {fields.length > 0 && (
        <Card>
          <InfoTable>
            {fields.map(([name, field]) => {
              const id = `setting-${name}`
              const label = labelOf(name, field)
              const range = limits(field)
              const invalid = refused.includes(name)
              const help = [
                field.description,
                ...(range ? [text.range(...range)] : []),
              ]
                .filter(Boolean)
                .join(' · ')
              const value = draft[name]
              return (
                <FormRow
                  key={name}
                  group={field.type === 'boolean' ? 'switch' : undefined}
                  help={help || undefined}
                  id={id}
                  label={label}
                >
                  {field.type === 'boolean' ? (
                    <Switch
                      checked={Boolean(value)}
                      label={label}
                      onChange={(checked) => change(name, checked)}
                    >
                      {value ? text.on : text.off}
                    </Switch>
                  ) : field.enum ? (
                    <Box maxW="280px">
                      <SelectField
                        hideLabel
                        id={id}
                        label={label}
                        onChange={(chosen) =>
                          change(
                            name,
                            field.enum?.find(
                              (option) => String(option) === chosen,
                            ),
                          )
                        }
                        options={field.enum.map((option) => ({
                          label: String(option),
                          value: String(option),
                        }))}
                        value={String(value ?? '')}
                      />
                    </Box>
                  ) : (
                    <>
                      <Box maxW={isNumber(field) ? '96px' : '400px'}>
                        <TextInput
                          aria-describedby={
                            invalid ? `${rowHelp(id)} ${id}-error` : rowHelp(id)
                          }
                          autoComplete="off"
                          id={id}
                          inputMode={isNumber(field) ? 'numeric' : undefined}
                          invalid={invalid}
                          onChange={({ currentTarget }) =>
                            change(name, currentTarget.value)
                          }
                          value={String(value ?? '')}
                        />
                      </Box>
                      {invalid && (
                        <FieldError id={id}>
                          {range ? text.rangeError(...range) : text.check(1)}
                        </FieldError>
                      )}
                    </>
                  )}
                </FormRow>
              )
            })}
          </InfoTable>
        </Card>
      )}
    </SettingsBody>
  )
}
