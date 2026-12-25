import type { Difference } from '@/components/content/ConflictCompare'
import type { EditWords, SeenEdit } from '@/components/content/edit-text'
import { type ContentEdit, languageName } from '@/lib/content-edit'
import type { Locale } from '@/lib/locale'
import { retentionName } from '@/lib/retention'

import type { FormChanges, FormField } from './api'
import { messagePart, takesHint, takesOptions } from './form-draft'
import { type FormText, formText } from './form-text'

export interface FormConflict {
  edit: ContentEdit
  part: string
}

const WORDS = {
  en: {
    back: 'Back to editing',
    changed: (who, time, what) => `${who} changed ${what} at ${time}.`,
    compare: (who, time, what) =>
      `Shows only what differs from ${what} that ${who} saved at ${time}.`,
    compareAll:
      'Shows only what differs from the latest version that others saved.',
    compareTitle: 'Compare with the latest version',
    copy: 'You can go back to editing and correct what you need.',
    deleted: (who, time) =>
      `${who} deleted this form at ${time}, so it cannot be saved. What you changed is still on the screen. Copy the parts you need.`,
    deletedTitle: 'This form was deleted',
    empty: 'Empty',
    kept: (who) =>
      `What you changed is still here. "Save anyway" replaces the changes of ${who} with yours.`,
    latest: 'Latest',
    list: 'To the list',
    mine: 'What I changed',
    same: 'Nothing differs from the latest version.',
    save: 'Save anyway',
    show: 'Show latest version',
    title: 'Someone else changed this first',
  },
  ko: {
    back: '편집으로 돌아가기',
    changed: (who, time, what) =>
      `${who} 관리자가 ${time}에 ${what} 고쳤습니다.`,
    compare: (who, time, what) =>
      `${who} 관리자가 ${time}에 저장한 ${what} 다른 것만 보여 줍니다.`,
    compareAll: '다른 관리자가 저장한 최신 내용과 다른 것만 보여 줍니다.',
    compareTitle: '최신 내용과 비교',
    copy: '필요한 부분은 편집으로 돌아가 고칠 수 있습니다.',
    deleted: (who, time) =>
      `${who} 관리자가 ${time}에 이 폼을 삭제해서 저장할 수 없습니다. 내가 고친 내용은 아직 화면에 있으니 필요한 부분을 복사해 두세요.`,
    deletedTitle: '이 폼이 삭제되었습니다',
    empty: '비어 있음',
    kept: (who) =>
      `내가 고친 내용은 그대로 있습니다. [그래도 저장]을 누르면 ${who} 관리자가 고친 내용이 내 내용으로 바뀝니다.`,
    latest: '최신 내용',
    list: '목록으로',
    mine: '내가 고친 내용',
    same: '최신 내용과 다른 것이 없습니다.',
    save: '그래도 저장',
    show: '최신 내용 보기',
    title: '다른 관리자가 먼저 고쳤습니다',
  },
} satisfies Record<Locale, EditWords>

/** What only the comparison of forms says. */
const VALUES = {
  en: {
    noField: 'This field is not there',
    off: 'Off',
    on: 'On',
    order: 'Order of the fields',
    responses: (count: number) => `${count} per hour`,
  },
  ko: {
    noField: '이 항목이 없음',
    off: '꺼짐',
    on: '켜짐',
    order: '항목 순서',
    responses: (count: number) => `${count}건`,
  },
}

export const conflictWords = (locale: Locale): EditWords => WORDS[locale]

/** How sentences name a part of a form. */
function nameOf(part: string, languages: string[], locale: Locale) {
  const language = languages.find((code) => messagePart(code) === part)
  if (locale === 'en') {
    const name = language
      ? `the ${languageName(language, locale)} message`
      : ({
          description: 'the description',
          enabled: 'whether it accepts responses',
          fields: 'the fields',
          maxSubmissionsPerHour: 'the responses per hour',
          name: 'the name',
          notify: 'the addresses for notifications',
          period: 'how long responses stay',
        }[part] ?? part)
    return { changed: name, saved: name }
  }
  if (language) {
    const name = `${languageName(language, locale)} 완료 문구`
    return { changed: `${name}를`, saved: `${name}와` }
  }
  // All of these end in a consonant.
  const text = formText(locale)
  const name =
    {
      description: text.description,
      enabled: text.open,
      fields: text.fields,
      maxSubmissionsPerHour: text.limit,
      name: text.name,
      period: text.period.label,
    }[part] ?? part
  if (part === 'notify') {
    const { label } = text.notify
    return { changed: `${label}를`, saved: `${label}와` }
  }
  return { changed: `${name}을`, saved: `${name}과` }
}

export const formEdits = (
  conflicts: FormConflict[],
  languages: string[],
  locale: Locale,
): SeenEdit[] =>
  conflicts.map(({ edit, part }) => ({
    ...nameOf(part, languages, locale),
    at: edit.editedAt ?? '',
    by: edit.editedBy ?? '',
    part,
  }))

/** The settings of a field, a line for each. */
function describe(field: FormField, withLabel: boolean, text: FormText) {
  const { details, kind, label, maxFiles, options, placeholder, required } =
    field
  return [
    ...(withLabel ? [`${text.label}: ${label}`] : []),
    text.kinds[kind] + (required ? ` · ${text.required}` : ''),
    ...(takesOptions(kind) ? [`${text.options}: ${options.join(', ')}`] : []),
    ...(takesHint(kind) && placeholder ? [`${text.hint}: ${placeholder}`] : []),
    ...(kind === 'file'
      ? [`${text.files}: ${text.fileCount(maxFiles ?? 1)}`]
      : []),
    ...(details ? [`${text.details}: ${details}`] : []),
  ].join('\n')
}

function fieldDifferences(
  mine: FormField[],
  latest: FormField[],
  locale: Locale,
): Omit<Difference, 'part'>[] {
  const text = formText(locale)
  const { noField, order } = VALUES[locale]
  const inBoth = (list: FormField[], other: FormField[]) =>
    list.filter(({ id }) => other.some((field) => field.id === id))
  const ids = new Set([...mine, ...latest].map(({ id }) => id))

  const found = [...ids].flatMap((id) => {
    const own = mine.find((field) => field.id === id)
    const theirs = latest.find((field) => field.id === id)
    const renamed = Boolean(own && theirs && own.label !== theirs.label)
    const sides = {
      latest: theirs ? describe(theirs, renamed, text) : noField,
      mine: own ? describe(own, renamed, text) : noField,
    }
    return sides.latest === sides.mine
      ? []
      : [{ ...sides, label: (own ?? theirs)?.label ?? '' }]
  })
  const moved =
    inBoth(mine, latest)
      .map(({ id }) => id)
      .join() !==
    inBoth(latest, mine)
      .map(({ id }) => id)
      .join()
  const names = (list: FormField[]) => list.map(({ label }) => label).join(', ')
  return moved
    ? [...found, { label: order, latest: names(latest), mine: names(mine) }]
    : found
}

/** What differs in these parts of the form. */
export function differencesIn(
  parts: string[],
  mine: FormChanges,
  latest: FormChanges,
  languages: string[],
  locale: Locale,
): Difference[] {
  const text = formText(locale)
  const values = VALUES[locale]
  const read = (form: FormChanges, part: string): string => {
    const language = languages.find((code) => messagePart(code) === part)
    if (language) {
      return language === languages[0]
        ? form.successMessage
        : (form.successMessageTranslations[language] ?? '')
    }
    if (part === 'enabled') return form.enabled ? values.on : values.off
    if (part === 'maxSubmissionsPerHour') {
      return values.responses(form.maxSubmissionsPerHour)
    }
    if (part === 'notify') return form.notify.join('\n')
    if (part === 'period') {
      return form.period.ofSite
        ? text.period.ofSiteShort
        : retentionName(form.period.months, locale)
    }
    return part === 'description' ? form.description : form.name
  }
  const labels: Record<string, string> = {
    description: text.description,
    enabled: text.open,
    maxSubmissionsPerHour: text.limit,
    name: text.name,
    notify: text.notify.label,
    period: text.period.label,
    ...Object.fromEntries(
      languages.map((code) => [
        messagePart(code),
        languages.length > 1
          ? `${text.message} (${languageName(code, locale)})`
          : text.message,
      ]),
    ),
  }
  return parts.flatMap((part) => {
    if (part === 'fields') {
      return fieldDifferences(mine.fields, latest.fields, locale).map(
        (difference) => ({ ...difference, part }),
      )
    }
    const sides = { latest: read(latest, part), mine: read(mine, part) }
    return sides.latest === sides.mine
      ? []
      : [{ ...sides, label: labels[part] ?? part, part }]
  })
}
