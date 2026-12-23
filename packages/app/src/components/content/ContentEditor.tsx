'use client'

import { Box, Flex, Text, VStack } from '@devup-ui/react'
import { useQuery } from '@tanstack/react-query'
import { useEffect, useId, useState } from 'react'

import { LeaveDialog } from '@/components/common/LeaveDialog'
import { LeaveGuard } from '@/components/common/LeaveGuard'
import { RichTextEditor } from '@/components/editor/RichTextEditor'
import {
  type ContentEntry,
  ContentRequestError,
  mutate,
  parseEntry,
  requestError,
} from '@/lib/content'
import {
  accountName,
  type ContentConflict,
  type ContentDeletion,
  withNames,
} from '@/lib/content-edit'
import { isRichText, plainText } from '@/lib/rich-text'
import { siteQuery } from '@/lib/site'

import { ConflictCompare, type Difference } from './ConflictCompare'
import { ConflictNotice } from './ConflictNotice'
import { DeletedNotice } from './DeletedNotice'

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

interface ContentForm {
  title: string
  slug: string
  fields: Record<string, unknown>
}

const isImage = (...values: unknown[]) =>
  values.some(
    (value) => typeof value === 'string' && value.startsWith('media:'),
  )

const same = (a: unknown, b: unknown) => JSON.stringify(a) === JSON.stringify(b)

/** Only what the person changed, so that the rest cannot undo other edits. */
function changesOf(form: ContentForm, opened: ContentEntry) {
  const changed = Object.keys(form.fields).filter(
    (name) => !same(form.fields[name], opened.fields[name]),
  )
  const images = changed.filter((name) =>
    isImage(form.fields[name], opened.fields[name]),
  )
  return {
    ...(form.title !== opened.title && { title: form.title }),
    ...(form.slug !== opened.slug && { slug: form.slug }),
    ...(changed.length > 0 && {
      fields: form.fields,
      fieldsToSave:
        images.length === 0
          ? 'content'
          : images.length === changed.length
            ? 'media'
            : 'all',
    }),
  }
}

const asText = (value: unknown) =>
  value === null || value === undefined
    ? ''
    : typeof value === 'string'
      ? value
      : isRichText(value)
        ? plainText(value)
        : JSON.stringify(value, null, 2)

function differencesOf(
  form: ContentForm,
  latest: ContentEntry,
  schema: ContentFieldSchema,
  conflicts: ContentConflict[],
): Difference[] {
  const all = [
    { label: 'Title', latest: latest.title, mine: form.title, part: 'content' },
    { label: 'Slug', latest: latest.slug, mine: form.slug, part: 'slug' },
    ...Object.entries(schema.properties ?? {}).map(([name, field]) => ({
      label: fieldLabel(name, concreteSchema(field)),
      latest: asText(latest.fields[name]),
      mine: asText(form.fields[name]),
      part: isImage(latest.fields[name], form.fields[name])
        ? 'media'
        : 'content',
    })),
  ] as Difference[]
  return all.filter(
    ({ latest: theirs, mine, part }) =>
      theirs !== mine && conflicts.some((conflict) => conflict.part === part),
  )
}

function cloneFields(value: Record<string, unknown>) {
  return JSON.parse(JSON.stringify(value)) as Record<string, unknown>
}

function emptyForm(defaultValue: Record<string, unknown>): ContentForm {
  return { fields: cloneFields(defaultValue), slug: '', title: '' }
}

function formFromEntry(entry: ContentEntry): ContentForm {
  return {
    fields: cloneFields(entry.fields),
    slug: entry.slug,
    title: entry.title,
  }
}

function fieldLabel(name: string, schema: ContentFieldSchema) {
  if (schema.title) return schema.title
  return name
    .replace(/([a-z0-9])([A-Z])/g, '$1 $2')
    .replaceAll('_', ' ')
    .replace(/^./, (letter) => letter.toUpperCase())
}

function concreteSchema(schema: ContentFieldSchema) {
  return schema.anyOf?.find((candidate) => candidate.type !== 'null') ?? schema
}

function schemaType(schema: ContentFieldSchema) {
  return Array.isArray(schema.type)
    ? schema.type.find((type) => type !== 'null')
    : schema.type
}

function formatDate(value: string | null) {
  if (value === null) return 'Not published'
  const date = new Date(value)
  return Number.isNaN(date.getTime()) ? 'Unknown time' : date.toLocaleString()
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
function isRequired(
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
  /** Formatted text, written in the editor. */
  rich: boolean
  onChange: (value: unknown) => void
  required: boolean
  schema: ContentFieldSchema
  value: unknown
}

function FieldEditor({
  name,
  onChange,
  required,
  rich,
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
  } else if (rich) {
    control = (
      <RichTextEditor
        labelledBy={`${id}-label`}
        onChange={onChange}
        value={isRichText(value) ? value : { html: '' }}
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
      {rich ? (
        <Text color="$title" id={`${id}-label`} typography="body600">
          {label}
          {required ? ' *' : ''}
        </Text>
      ) : (
        <Text as="label" color="$title" htmlFor={id} typography="body600">
          {label}
          {required ? ' *' : ''}
        </Text>
      )}
      {control}
      {field.description ? (
        <Text color="$caption" typography="caption">
          {field.description}
        </Text>
      ) : null}
    </VStack>
  )
}

/** Writes one entry. CT-06 replaces how it looks. */
export function ContentEditor({
  apiPath,
  defaultValue,
  id,
  onClose,
  onCreated,
  schema,
}: {
  apiPath: string
  defaultValue: Record<string, unknown>
  /** Null for a new entry. */
  id: string | null
  onClose: () => void
  onCreated: (id: string) => void
  schema: ContentFieldSchema
}) {
  const [selected, setSelected] = useState<ContentEntry | null>(null)
  const [creating, setCreating] = useState(id === null)
  const [form, setForm] = useState<ContentForm>(() => emptyForm(defaultValue))
  const [saving, setSaving] = useState(false)
  const [error, setError] = useState('')
  const [notice, setNotice] = useState('')
  const [conflicts, setConflicts] = useState<ContentConflict[]>([])
  const [latest, setLatest] = useState<ContentEntry | null>(null)
  const [deletion, setDeletion] = useState<ContentDeletion | null>(null)
  // What to do once the person agrees to lose the changes.
  const [leave, setLeave] = useState<(() => void) | null>(null)
  const language = useQuery(siteQuery).data?.defaultLocale ?? 'ko'
  const dirty = creating
    ? !same(form, emptyForm(defaultValue))
    : selected !== null && Object.keys(changesOf(form, selected)).length > 0

  useEffect(() => {
    if (id === null) return
    let cancelled = false
    void fetch(`${apiPath}/${id}`)
      .then(async (response) => {
        if (!response.ok) {
          throw await requestError(response, 'Could not load content.')
        }
        return parseEntry(await response.json())
      })
      .then((entry) => {
        if (cancelled || entry === null) return
        setSelected(entry)
        setForm(formFromEntry(entry))
      })
      .catch((cause: unknown) => {
        if (cancelled) return
        setError(
          cause instanceof Error ? cause.message : 'Could not load content.',
        )
      })
    return () => {
      cancelled = true
    }
  }, [apiPath, id])

  function updateField(name: string, value: unknown) {
    setForm((current) => ({
      ...current,
      fields: { ...current.fields, [name]: value },
    }))
  }

  /** Runs at once, or after a question if there is something to lose. */
  function leaveTo(action: () => void) {
    if (dirty) setLeave(() => action)
    else action()
  }

  /** True if a dialog explains the failure and what can be done. */
  async function explain(cause: unknown) {
    if (!(cause instanceof ContentRequestError)) return false
    const { body } = cause
    if (body.code === 'EDIT_CONFLICT' && Array.isArray(body.conflicts)) {
      setConflicts(await withNames(body.conflicts as ContentConflict[]))
      return true
    }
    if (body.code === 'DELETED') {
      setDeletion({
        deletedAt: String(body.deletedAt),
        deletedBy: await accountName(String(body.deletedBy)),
      })
      return true
    }
    return false
  }

  async function showLatest() {
    try {
      const response = await fetch(`${apiPath}/${selected?.id}`)
      if (!response.ok) {
        throw await requestError(response, 'Could not load content.')
      }
      const entry = parseEntry(await response.json())
      if (entry === null)
        throw new Error('The server returned invalid content data.')
      // The comparison names the edits that it shows, not the ones before.
      const edits = {
        content: entry.contentEdit,
        media: entry.mediaEdit,
        slug: entry.slugEdit,
      }
      setConflicts(
        await withNames(
          conflicts.map(({ part }) => ({ edit: edits[part], part })),
        ),
      )
      setLatest(entry)
    } catch (cause) {
      setConflicts([])
      if (!(await explain(cause))) {
        setError(
          cause instanceof Error ? cause.message : 'Could not load content.',
        )
      }
    }
  }

  function closeConflict() {
    setConflicts([])
    setLatest(null)
  }

  async function save(shown: ContentConflict[] = []) {
    if (!creating && !dirty) {
      setNotice('Changes saved.')
      return
    }
    closeConflict()
    setSaving(true)
    setError('')
    setNotice('')
    try {
      const result = creating
        ? await mutate<unknown>(apiPath, 'POST', form)
        : await mutate<unknown>(`${apiPath}/${selected?.id}`, 'PUT', {
            ...(selected && changesOf(form, selected)),
            base: {
              content: selected?.contentEdit.revision,
              media: selected?.mediaEdit.revision,
              slug: selected?.slugEdit.revision,
              // Saving anyway undoes only the edits that were on screen.
              ...Object.fromEntries(
                shown.map(({ edit, part }) => [part, edit.revision]),
              ),
            },
          })
      const entry = parseEntry(result)
      if (entry === null)
        throw new Error('The server returned invalid content data.')
      setSelected(entry)
      setCreating(false)
      setForm(formFromEntry(entry))
      setNotice(creating ? 'Draft created.' : 'Changes saved.')
      if (creating) onCreated(entry.id)
    } catch (cause) {
      if (!(await explain(cause))) {
        setError(
          cause instanceof Error ? cause.message : 'Could not save content.',
        )
      }
    } finally {
      setSaving(false)
    }
  }

  async function transition(action: 'publish' | 'unpublish') {
    if (selected === null) return
    setSaving(true)
    setError('')
    setNotice('')
    try {
      const result = await mutate<unknown>(
        `${apiPath}/${selected.id}/${action}`,
        'POST',
      )
      const entry = parseEntry(result)
      if (entry === null)
        throw new Error('The server returned invalid content data.')
      setSelected(entry)
      setForm(formFromEntry(entry))
      setNotice(
        action === 'publish' ? 'Entry published.' : 'Entry returned to draft.',
      )
    } catch (cause) {
      setError(
        cause instanceof Error ? cause.message : `Could not ${action} content.`,
      )
    } finally {
      setSaving(false)
    }
  }

  async function remove() {
    if (
      selected === null ||
      !window.confirm(`Delete "${selected.title}"? This cannot be undone.`)
    ) {
      return
    }
    setSaving(true)
    setError('')
    try {
      await mutate<unknown>(`${apiPath}/${selected.id}`, 'DELETE')
      onClose()
    } catch (cause) {
      setError(
        cause instanceof Error ? cause.message : 'Could not delete content.',
      )
    } finally {
      setSaving(false)
    }
  }

  const fields = schema.properties ?? {}

  return (
    <Box p={[4, null, 8]}>
      {dirty && <LeaveGuard />}
      {leave && (
        <LeaveDialog
          onLeave={() => {
            setLeave(null)
            leave()
          }}
          onStay={() => setLeave(null)}
        />
      )}
      {conflicts.length > 0 && latest === null && (
        <ConflictNotice
          conflicts={conflicts}
          language={language}
          onClose={closeConflict}
          onSave={() => void save(conflicts)}
          onShow={() => void showLatest()}
        />
      )}
      {latest && (
        <ConflictCompare
          conflicts={conflicts}
          differences={differencesOf(form, latest, schema, conflicts)}
          language={language}
          onClose={closeConflict}
          onSave={() => void save(conflicts)}
        />
      )}
      {deletion && (
        <DeletedNotice
          deletion={deletion}
          onClose={() => setDeletion(null)}
          onLeave={() => {
            onClose()
          }}
        />
      )}
      <VStack alignItems="stretch" gap={6} maxW="1040px">
        {error !== '' ? (
          <Box
            aria-live="assertive"
            bg="$errorBg"
            border="1px solid $error"
            borderRadius="12px"
            p={4}
          >
            <Text color="$error" typography="body">
              {error}
            </Text>
          </Box>
        ) : null}
        {notice !== '' ? (
          <Box
            aria-live="polite"
            bg="$successBg"
            border="1px solid $success"
            borderRadius="12px"
            p={4}
          >
            <Text color="$success" typography="body">
              {notice}
            </Text>
          </Box>
        ) : null}

        {creating || selected ? (
          <Box
            bg="$containerBackground"
            border="1px solid $border"
            borderRadius="12px"
            p={[4, null, 6]}
          >
            <Box
              as="form"
              onSubmit={(event: React.FormEvent<HTMLFormElement>) => {
                event.preventDefault()
                void save()
              }}
            >
              <VStack alignItems="stretch" gap={5}>
                <Flex
                  alignItems="center"
                  gap={3}
                  justifyContent="space-between"
                >
                  <VStack alignItems="flex-start" gap={1}>
                    <Text color="$title" typography="h3">
                      {creating ? 'New draft' : 'Edit entry'}
                    </Text>
                    {!creating && selected ? (
                      <Text color="$caption" typography="caption">
                        Author {selected.author} / Published{' '}
                        {formatDate(selected.publishedAt)}
                      </Text>
                    ) : null}
                  </VStack>
                  <Box
                    as="button"
                    bg="transparent"
                    border="none"
                    color="$caption"
                    cursor="pointer"
                    onClick={() => leaveTo(onClose)}
                    type="button"
                  >
                    Close
                  </Box>
                </Flex>

                <VStack alignItems="stretch" gap={2}>
                  <Text
                    as="label"
                    color="$title"
                    htmlFor="content-title"
                    typography="body600"
                  >
                    Title *
                  </Text>
                  <Box
                    _focus={{ borderColor: '$primary' }}
                    as="input"
                    bg="$containerBackground"
                    border="1px solid $border"
                    borderRadius="8px"
                    color="$text"
                    id="content-title"
                    onChange={(event: React.ChangeEvent<HTMLInputElement>) =>
                      setForm((current) => ({
                        ...current,
                        title: event.target.value,
                      }))
                    }
                    outline="none"
                    p={3}
                    required
                    value={form.title}
                  />
                </VStack>
                <VStack alignItems="stretch" gap={2}>
                  <Text
                    as="label"
                    color="$title"
                    htmlFor="content-slug"
                    typography="body600"
                  >
                    Slug *
                  </Text>
                  <Box
                    _focus={{ borderColor: '$primary' }}
                    as="input"
                    bg="$containerBackground"
                    border="1px solid $border"
                    borderRadius="8px"
                    color="$text"
                    id="content-slug"
                    onChange={(event: React.ChangeEvent<HTMLInputElement>) =>
                      setForm((current) => ({
                        ...current,
                        slug: event.target.value,
                      }))
                    }
                    outline="none"
                    p={3}
                    placeholder="about-us"
                    required
                    value={form.slug}
                  />
                </VStack>

                {Object.entries(fields).map(([name, field]) => (
                  <FieldEditor
                    key={name}
                    name={name}
                    onChange={(value) => updateField(name, value)}
                    required={isRequired(schema, name)}
                    rich={isRichText(defaultValue[name])}
                    schema={field}
                    value={form.fields[name]}
                  />
                ))}

                <Flex flexWrap="wrap" gap={2}>
                  <Box
                    _hover={{ bg: '$primaryDark' }}
                    as="button"
                    bg="$primary"
                    border="none"
                    borderRadius="8px"
                    color="white"
                    cursor={saving ? 'not-allowed' : 'pointer'}
                    disabled={saving}
                    fontWeight="600"
                    px={4}
                    py={3}
                    type="submit"
                  >
                    {saving
                      ? 'Saving...'
                      : creating
                        ? 'Create draft'
                        : 'Save changes'}
                  </Box>
                  {!creating && selected?.status === 'draft' ? (
                    <Box
                      as="button"
                      bg="$success"
                      border="none"
                      borderRadius="8px"
                      color="white"
                      cursor={saving ? 'not-allowed' : 'pointer'}
                      disabled={saving}
                      onClick={() => void transition('publish')}
                      px={4}
                      py={3}
                      type="button"
                    >
                      Publish
                    </Box>
                  ) : null}
                  {!creating && selected?.status === 'published' ? (
                    <Box
                      as="button"
                      bg="$warning"
                      border="none"
                      borderRadius="8px"
                      color="white"
                      cursor={saving ? 'not-allowed' : 'pointer'}
                      disabled={saving}
                      onClick={() => void transition('unpublish')}
                      px={4}
                      py={3}
                      type="button"
                    >
                      Return to draft
                    </Box>
                  ) : null}
                  {!creating ? (
                    <Box
                      as="button"
                      bg="$containerBackground"
                      border="1px solid $error"
                      borderRadius="8px"
                      color="$error"
                      cursor={saving ? 'not-allowed' : 'pointer'}
                      disabled={saving}
                      onClick={() => void remove()}
                      px={4}
                      py={3}
                      type="button"
                    >
                      Delete
                    </Box>
                  ) : null}
                </Flex>
              </VStack>
            </Box>
          </Box>
        ) : null}
      </VStack>
    </Box>
  )
}
