'use client'

import { Box, Flex, Text, VStack } from '@devup-ui/react'
import { useId, useState } from 'react'

import { isRichText, plainText } from '@/lib/rich-text'

export interface ContentFieldSchema {
  anyOf?: ContentFieldSchema[]
  default?: unknown
  description?: string
  enum?: Array<string | number>
  format?: string
  items?: ContentFieldSchema
  properties?: Record<string, ContentFieldSchema>
  required?: string[]
  title?: string
  type?: string | string[]
}

export const asText = (value: unknown) =>
  value === null || value === undefined
    ? ''
    : typeof value === 'string'
      ? value
      : isRichText(value)
        ? plainText(value)
        : JSON.stringify(value, null, 2)

export function fieldLabel(name: string, schema: ContentFieldSchema) {
  if (schema.title) return schema.title
  return name
    .replace(/([a-z0-9])([A-Z])/g, '$1 $2')
    .replaceAll('_', ' ')
    .replace(/^./, (letter) => letter.toUpperCase())
}

export function concreteSchema(schema: ContentFieldSchema) {
  return schema.anyOf?.find((candidate) => candidate.type !== 'null') ?? schema
}

export function schemaType(schema: ContentFieldSchema) {
  return Array.isArray(schema.type)
    ? schema.type.find((type) => type !== 'null')
    : schema.type
}

interface JsonFieldProps {
  id: string
  onChange: (value: unknown) => void
  required: boolean
  value: unknown
}

function JsonField({ id, onChange, required, value }: JsonFieldProps) {
  const [raw, setRaw] = useState(() => JSON.stringify(value, null, 2))
  const [invalid, setInvalid] = useState(false)

  return (
    <VStack alignItems="stretch" gap={1}>
      <Box
        aria-invalid={invalid}
        as="textarea"
        bg="$containerBackground"
        border={invalid ? '1px solid $error' : '1px solid $border'}
        borderRadius="8px"
        color="$text"
        fontFamily="ui-monospace, SFMono-Regular, Consolas, monospace"
        id={id}
        minH="128px"
        onChange={(event: React.ChangeEvent<HTMLTextAreaElement>) => {
          const next = event.target.value
          setRaw(next)
          try {
            onChange(JSON.parse(next))
            setInvalid(false)
          } catch {
            setInvalid(true)
          }
        }}
        outline="none"
        p={3}
        required={required}
        value={raw}
      />
      {invalid ? (
        <Text color="$error" typography="caption">
          Enter valid JSON before saving.
        </Text>
      ) : null}
    </VStack>
  )
}

const isNullable = ({ type }: ContentFieldSchema) =>
  [type].flat().includes('null')

/** Every field is part of the data, but some have a value to fall back on. */
export function isRequired(
  { properties, required }: ContentFieldSchema,
  name: string,
) {
  const field = properties?.[name]
  return Boolean(
    required?.includes(name) &&
    field &&
    field.default === undefined &&
    !isNullable(field),
  )
}

interface FieldEditorProps {
  name: string
  onChange: (value: unknown) => void
  required: boolean
  schema: ContentFieldSchema
  value: unknown
}

/** Values other than texts and images, by the schema of the collection. */
export function FieldEditor({
  name,
  onChange,
  required,
  schema,
  value,
}: FieldEditorProps) {
  const fallbackId = useId()
  const id = `content-${name}-${fallbackId.replaceAll(':', '')}`
  const field = concreteSchema(schema)
  const type = schemaType(field)
  const nullable = isNullable(field)
  const label = fieldLabel(name, field)

  let control: React.ReactNode
  if (field.enum) {
    control = (
      <Box
        as="select"
        bg="$containerBackground"
        border="1px solid $border"
        borderRadius="8px"
        color="$text"
        id={id}
        onChange={(event: React.ChangeEvent<HTMLSelectElement>) =>
          onChange(event.target.value)
        }
        p={3}
        required={required}
        value={String(value ?? '')}
      >
        {!required ? <option value="">None</option> : null}
        {field.enum.map((option) => (
          <option key={String(option)} value={option}>
            {option}
          </option>
        ))}
      </Box>
    )
  } else if (type === 'boolean') {
    control = (
      <Flex alignItems="center" gap={3}>
        <Box
          as="input"
          checked={Boolean(value)}
          id={id}
          onChange={(event: React.ChangeEvent<HTMLInputElement>) =>
            onChange(event.target.checked)
          }
          type="checkbox"
        />
        <Text color="$caption" typography="body">
          Enabled
        </Text>
      </Flex>
    )
  } else if (type === 'number' || type === 'integer') {
    control = (
      <Box
        _focus={{ borderColor: '$primary' }}
        as="input"
        bg="$containerBackground"
        border="1px solid $border"
        borderRadius="8px"
        color="$text"
        id={id}
        onChange={(event: React.ChangeEvent<HTMLInputElement>) =>
          onChange(
            event.target.value === '' ? null : event.target.valueAsNumber,
          )
        }
        outline="none"
        p={3}
        required={required}
        step={type === 'integer' ? 1 : 'any'}
        type="number"
        value={typeof value === 'number' ? value : ''}
      />
    )
  } else if (type === 'array' || type === 'object') {
    control = (
      <JsonField
        key={`${id}-${JSON.stringify(value)}`}
        id={id}
        onChange={onChange}
        required={required}
        value={value}
      />
    )
  } else {
    const multiline =
      field.format === 'textarea' || /body|content|description/i.test(name)
    control = multiline ? (
      <Box
        _focus={{ borderColor: '$primary' }}
        as="textarea"
        bg="$containerBackground"
        border="1px solid $border"
        borderRadius="8px"
        color="$text"
        id={id}
        minH="144px"
        onChange={(event: React.ChangeEvent<HTMLTextAreaElement>) =>
          onChange(
            event.target.value === '' && nullable ? null : event.target.value,
          )
        }
        outline="none"
        p={3}
        required={required}
        value={asText(value)}
      />
    ) : (
      <Box
        _focus={{ borderColor: '$primary' }}
        as="input"
        bg="$containerBackground"
        border="1px solid $border"
        borderRadius="8px"
        color="$text"
        id={id}
        onChange={(event: React.ChangeEvent<HTMLInputElement>) =>
          onChange(
            event.target.value === '' && nullable ? null : event.target.value,
          )
        }
        outline="none"
        p={3}
        placeholder={/image|media/i.test(name) ? 'media:0123...' : undefined}
        required={required}
        type="text"
        value={typeof value === 'string' ? value : ''}
      />
    )
  }

  return (
    <VStack alignItems="stretch" gap={2}>
      <Text as="label" color="$title" htmlFor={id} typography="body600">
        {label}
        {required ? ' *' : ''}
      </Text>
      {control}
      {field.description ? (
        <Text color="$caption" typography="caption">
          {field.description}
        </Text>
      ) : null}
    </VStack>
  )
}
