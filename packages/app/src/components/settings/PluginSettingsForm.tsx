'use client'

import { Box, Text, VStack } from '@devup-ui/react'
import { useEffect, useState } from 'react'

import { FieldError } from '@/components/common/Field'
import { type Locale, useLocale } from '@/lib/locale'

export interface SettingsSchema {
  description?: string
  enum?: Array<string | number>
  format?: string
  properties?: Record<string, SettingsSchema>
  required?: string[]
  title?: string
  type?: string
}

interface PluginSettingsFormProps {
  apiPath: string
  defaultValue: Record<string, unknown>
  pluginName: string
  schema: SettingsSchema
}

/** Refusals that belong to one field, by the code the server gives them. */
const REFUSALS: Record<
  string,
  { field: string; text: Record<Locale, string> }
> = {
  DEFAULT_LANGUAGE_IN_USE: {
    field: 'defaultLocale',
    text: {
      en: 'The default language cannot change because there is content.',
      ko: '콘텐츠가 있어서 기본 언어를 바꿀 수 없습니다.',
    },
  },
}

function fieldLabel(name: string, schema: SettingsSchema) {
  if (schema.title) return schema.title
  return name
    .replace(/([a-z0-9])([A-Z])/g, '$1 $2')
    .replaceAll('_', ' ')
    .replace(/^./, (letter) => letter.toUpperCase())
}

export function PluginSettingsForm({
  apiPath,
  defaultValue,
  pluginName,
  schema,
}: PluginSettingsFormProps) {
  const [value, setValue] = useState<Record<string, unknown>>(defaultValue)
  const [status, setStatus] = useState('Loading settings…')
  const [saving, setSaving] = useState(false)
  const [refusal, setRefusal] = useState('')
  const locale = useLocale()

  useEffect(() => {
    const controller = new AbortController()

    void fetch(apiPath, { signal: controller.signal })
      .then(async (response) => {
        if (!response.ok) throw new Error('Could not load settings')
        setValue(await response.json())
        setStatus('')
      })
      .catch((error: unknown) => {
        if (error instanceof Error && error.name !== 'AbortError') {
          setStatus(error.message)
        }
      })

    return () => controller.abort()
  }, [apiPath])

  function update(name: string, nextValue: unknown) {
    setValue((current) => ({ ...current, [name]: nextValue }))
  }

  async function save(event: React.FormEvent<HTMLFormElement>) {
    event.preventDefault()
    setSaving(true)
    setStatus('')
    setRefusal('')

    try {
      const response = await fetch(apiPath, {
        body: JSON.stringify(value),
        headers: { 'Content-Type': 'application/json' },
        method: 'PUT',
      })
      if (!response.ok) {
        const body = (await response.json().catch(() => null)) as {
          code?: string
          error?: string
        } | null
        if (body?.code && REFUSALS[body.code]) {
          setRefusal(body.code)
          return
        }
        throw new Error(body?.error ?? 'Could not save settings')
      }
      setValue(await response.json())
      setStatus('Settings saved')
    } catch (error) {
      setStatus(
        error instanceof Error ? error.message : 'Could not save settings',
      )
    } finally {
      setSaving(false)
    }
  }

  // Lists have pages of their own. Their value goes back as it came.
  const fields = Object.entries(schema.properties ?? {}).filter(
    ([, field]) => field.type !== 'array' && field.type !== 'object',
  )

  return (
    <Box p={6}>
      <VStack alignItems="stretch" gap={6} maxW="720px">
        <VStack alignItems="flex-start" gap={2}>
          <Text color="$title" typography="h1">
            {pluginName} settings
          </Text>
          <Text color="$caption" typography="body">
            {schema.description ?? 'Configure this plugin.'}
          </Text>
        </VStack>

        <Box
          as="form"
          bg="$containerBackground"
          border="1px solid $border"
          borderRadius="12px"
          onSubmit={save}
          p={6}
        >
          <VStack alignItems="stretch" gap={5}>
            {fields.map(([name, field]) => {
              const id = `setting-${name}`
              const label = fieldLabel(name, field)
              const current = value[name]
              const refused = REFUSALS[refusal]
              const error =
                refused?.field === name ? refused.text[locale] : undefined

              if (field.type === 'boolean') {
                return (
                  <Box
                    key={name}
                    alignItems="center"
                    as="label"
                    display="flex"
                    gap={3}
                  >
                    <Box
                      as="input"
                      checked={Boolean(current)}
                      id={id}
                      onChange={(event: React.ChangeEvent<HTMLInputElement>) =>
                        update(name, event.target.checked)
                      }
                      type="checkbox"
                    />
                    <Text typography="body">{label}</Text>
                  </Box>
                )
              }

              return (
                <VStack key={name} alignItems="stretch" gap={2}>
                  <Text
                    as="label"
                    color="$title"
                    htmlFor={id}
                    typography="body600"
                  >
                    {label}
                  </Text>
                  {field.enum ? (
                    <Box
                      as="select"
                      bg="$containerBackground"
                      border="1px solid $border"
                      borderRadius="8px"
                      color="$text"
                      id={id}
                      onChange={(event: React.ChangeEvent<HTMLSelectElement>) =>
                        update(name, event.target.value)
                      }
                      p={3}
                      value={String(current ?? '')}
                    >
                      {field.enum.map((option) => (
                        <option key={String(option)} value={option}>
                          {option}
                        </option>
                      ))}
                    </Box>
                  ) : (
                    <Box
                      _focus={{ borderColor: error ? '$error' : '$primary' }}
                      aria-describedby={error ? `${id}-error` : undefined}
                      aria-invalid={error ? true : undefined}
                      as="input"
                      bg="$containerBackground"
                      border="1px solid"
                      borderColor={error ? '$error' : '$border'}
                      borderRadius="8px"
                      // Makes the border 2px without moving the text.
                      boxShadow={error ? 'inset 0 0 0 1px $error' : 'none'}
                      color="$text"
                      id={id}
                      onChange={(event: React.ChangeEvent<HTMLInputElement>) =>
                        update(
                          name,
                          field.type === 'integer' || field.type === 'number'
                            ? event.target.valueAsNumber
                            : event.target.value,
                        )
                      }
                      outline="none"
                      p={3}
                      required={schema.required?.includes(name)}
                      type={
                        field.type === 'integer' || field.type === 'number'
                          ? 'number'
                          : 'text'
                      }
                      value={String(current ?? '')}
                    />
                  )}
                  {error ? (
                    <Box role="alert">
                      <FieldError id={id}>{error}</FieldError>
                    </Box>
                  ) : null}
                  {field.description ? (
                    <Text color="$caption" typography="caption">
                      {field.description}
                    </Text>
                  ) : null}
                </VStack>
              )
            })}

            <Box
              _hover={{ bg: '$primaryDark' }}
              as="button"
              bg="$primary"
              border="none"
              borderRadius="8px"
              color="white"
              cursor={saving ? 'not-allowed' : 'pointer'}
              disabled={saving}
              p={3}
              type="submit"
            >
              {saving ? 'Saving…' : 'Save settings'}
            </Box>
            <Text
              aria-live="polite"
              color="$caption"
              minH="21px"
              typography="body"
            >
              {status}
            </Text>
          </VStack>
        </Box>
      </VStack>
    </Box>
  )
}
