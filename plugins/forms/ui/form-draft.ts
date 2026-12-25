import { isEmail } from '@/lib/email'

import type { FieldKind, Form, FormChanges, FormField, FormPeriod } from './api'

/** Kinds that people can add, in the order of the menu. */
export const NEW_KINDS = [
  'text',
  'textarea',
  'email',
  'phone',
  'number',
  'date',
  'select',
  'multiselect',
  'file',
  'consent',
] as const satisfies FieldKind[]

/** What the server takes. */
export const MOST = {
  addresses: 10,
  description: 500,
  details: 5000,
  fields: 20,
  files: 3,
  label: 100,
  limit: 10_000,
  message: 240,
  name: 120,
  option: 100,
  options: 50,
  placeholder: 160,
}

const HINTED: FieldKind[] = ['text', 'textarea', 'email', 'phone', 'number']
const PERSONAL: FieldKind[] = ['email', 'phone', 'file']

export const takesHint = (kind: FieldKind) => HINTED.includes(kind)
export const takesOptions = (kind: FieldKind) =>
  kind === 'select' || kind === 'multiselect'

export interface FormDraft {
  description: string
  enabled: boolean
  fields: FormField[]
  /** Text while someone types it. */
  limit: string
  /** Shown after sending, by language. */
  messages: Record<string, string>
  name: string
  /** One address in each line. */
  notify: string
  period: FormPeriod
}

export const draftOf = (form: Form, owner: string): FormDraft => ({
  description: form.description,
  enabled: form.enabled,
  fields: form.fields,
  limit: String(form.maxSubmissionsPerHour),
  messages: {
    ...form.successMessageTranslations,
    [owner]: form.successMessage,
  },
  name: form.name,
  notify: form.notify.join('\n'),
  period: form.period,
})

export const newDraft = (owner: string, message: string): FormDraft => ({
  description: '',
  enabled: true,
  fields: [],
  limit: '100',
  messages: { [owner]: message },
  name: '',
  notify: '',
  period: { months: null, ofSite: true },
})

/** What a kind needs that the field does not have yet. */
export function asKind(
  field: FormField,
  kind: FieldKind,
  consent: string,
): FormField {
  const next = { ...field, kind }
  if (takesOptions(kind) && field.options.length === 0) next.options = ['']
  if (kind === 'file') next.maxFiles = field.maxFiles ?? 1
  if (kind === 'consent' && !field.label.trim()) {
    next.label = consent
    next.required = true
  }
  return next
}

export function newField(kind: FieldKind, consent: string): FormField {
  // The answers of a response are stored under it, so it never changes.
  const id = `${kind}-${Math.random().toString(36).slice(2, 10)}`
  const empty = {
    details: null,
    id,
    kind,
    label: '',
    maxFiles: null,
    options: [],
    placeholder: null,
    required: false,
  }
  return asKind(empty, kind, consent)
}

/** Without what belongs to a kind that the field had before. */
const clean = (field: FormField): FormField => ({
  details: field.kind === 'consent' ? (field.details?.trim() ?? '') : null,
  id: field.id,
  kind: field.kind,
  label: field.label.trim(),
  maxFiles: field.kind === 'file' ? (field.maxFiles ?? 1) : null,
  options: takesOptions(field.kind)
    ? field.options.map((option) => option.trim())
    : [],
  placeholder: (takesHint(field.kind) && field.placeholder?.trim()) || null,
  required: field.required,
})

/** The addresses that someone has written, each of them once. */
export const addressesIn = (notify: string) => {
  // People also paste them with commas in between.
  const written = notify.split(/[\n,;]/).map((address) => address.trim())
  return written.filter(
    (address, at) =>
      address &&
      written.findIndex(
        (other) => other.toLowerCase() === address.toLowerCase(),
      ) === at,
  )
}

export const changesOf = (
  draft: FormDraft,
  languages: string[],
): FormChanges => {
  const [owner, ...others] = languages
  const messages = others.flatMap((code) => {
    const message = draft.messages[code]?.trim()
    return message ? [[code, message]] : []
  })
  return {
    description: draft.description.trim(),
    enabled: draft.enabled,
    fields: draft.fields.map(clean),
    maxSubmissionsPerHour: Number(draft.limit.trim()),
    name: draft.name.trim(),
    notify: addressesIn(draft.notify),
    period: draft.period,
    successMessage: draft.messages[owner]?.trim() ?? '',
    successMessageTranslations: Object.fromEntries(messages),
  }
}

/** Parts that are compared on their own, by the names that the server uses. */
const partsOf = (
  { successMessage, successMessageTranslations, ...rest }: FormChanges,
  [owner, ...others]: string[],
): Record<string, unknown> => ({
  ...rest,
  [messagePart(owner)]: successMessage,
  ...Object.fromEntries(
    others.map((code) => [
      messagePart(code),
      successMessageTranslations[code] ?? '',
    ]),
  ),
})

export const messagePart = (code: string) => `successMessage.${code}`

export function changedParts(
  before: FormChanges,
  after: FormChanges,
  languages: string[],
) {
  const known = partsOf(before, languages)
  return Object.entries(partsOf(after, languages))
    .filter(([part, value]) => {
      return JSON.stringify(value) !== JSON.stringify(known[part])
    })
    .map(([part]) => part)
}

/** Only these parts of the form, for the server to change. */
export function onlyParts(
  { successMessage, successMessageTranslations, ...rest }: FormChanges,
  parts: string[],
  [owner, ...others]: string[],
): Partial<FormChanges> {
  const translations = others.filter((code) =>
    parts.includes(messagePart(code)),
  )
  return {
    ...Object.fromEntries(
      Object.entries(rest).filter(([part]) => parts.includes(part)),
    ),
    ...(parts.includes(messagePart(owner)) && { successMessage }),
    ...(translations.length > 0 && {
      successMessageTranslations: Object.fromEntries(
        // An empty text removes the message.
        translations.map((code) => [
          code,
          successMessageTranslations[code] ?? '',
        ]),
      ),
    }),
  }
}

/** Labels of what tells about a person, if nobody is asked to agree to it. */
export const withoutConsent = (fields: FormField[]) =>
  fields.some(({ kind }) => kind === 'consent')
    ? []
    : fields
        .filter(({ kind }) => PERSONAL.includes(kind))
        .map(({ label }) => label.trim())

export type Reason =
  | 'address'
  | 'consentMissing'
  | 'detailsMissing'
  | 'labelMissing'
  | 'limit'
  | 'messageMissing'
  | 'nameMissing'
  | 'nameTaken'
  | 'noFields'
  | 'optionMissing'
  | 'optionTwice'
  | 'tooManyAddresses'

export interface Mistake {
  /** Id of the field of the form that it is in. */
  field?: string
  /** Id of the control on the page. */
  id: string
  reason: Reason
  /** What someone has written there, if there may be more than that. */
  value?: string
}

/** Everything that the server would refuse, from the top of the page down. */
export function mistakesIn(
  { fields, limit, messages, name, notify }: FormDraft,
  owner: string,
  taken: string,
): Mistake[] {
  const found: Mistake[] = []
  if (fields.length === 0) found.push({ id: 'add-field', reason: 'noFields' })
  for (const { details, id, kind, label, options } of fields) {
    const add = (part: string, reason: Reason) =>
      found.push({ field: id, id: `${id}-${part}`, reason })
    if (!label.trim()) {
      add('label', kind === 'consent' ? 'consentMissing' : 'labelMissing')
    }
    if (takesOptions(kind)) {
      const texts = options.map((option) => option.trim())
      texts.forEach((option, index) => {
        if (!option) add(`option-${index}`, 'optionMissing')
        else if (texts.indexOf(option) < index) {
          add(`option-${index}`, 'optionTwice')
        }
      })
    }
    if (kind === 'consent' && !details?.trim()) {
      add('details', 'detailsMissing')
    }
  }
  if (!name.trim()) found.push({ id: 'form-name', reason: 'nameMissing' })
  else if (name.trim() === taken) {
    found.push({ id: 'form-name', reason: 'nameTaken' })
  }
  if (!messages[owner]?.trim()) {
    found.push({ id: 'form-message', reason: 'messageMissing' })
  }
  const addresses = addressesIn(notify)
  const wrong = addresses.find((address) => !isEmail(address))
  if (wrong) found.push({ id: 'form-notify', reason: 'address', value: wrong })
  else if (addresses.length > MOST.addresses) {
    found.push({ id: 'form-notify', reason: 'tooManyAddresses' })
  }
  const count = Number(limit.trim())
  if (!/^\d+$/.test(limit.trim()) || count < 1 || count > MOST.limit) {
    found.push({ id: 'form-limit', reason: 'limit' })
  }
  return found
}
