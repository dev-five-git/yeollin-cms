'use client'

import { Box, Flex, Grid, Text, VStack } from '@devup-ui/react'
import { ArrowCounterClockwiseIcon } from '@phosphor-icons/react/dist/ssr/ArrowCounterClockwise'
import { ArrowLineDownIcon } from '@phosphor-icons/react/dist/ssr/ArrowLineDown'
import { DotsThreeVerticalIcon } from '@phosphor-icons/react/dist/ssr/DotsThreeVertical'
import { TrashIcon } from '@phosphor-icons/react/dist/ssr/Trash'
import { WifiSlashIcon } from '@phosphor-icons/react/dist/ssr/WifiSlash'
import { XIcon } from '@phosphor-icons/react/dist/ssr/X'
import { useQuery } from '@tanstack/react-query'
import { useEffect, useRef, useState } from 'react'

import { ActionSheet } from '@/components/common/ActionSheet'
import { Alert } from '@/components/common/Alert'
import { Badge } from '@/components/common/Badge'
import { BottomBar } from '@/components/common/BottomBar'
import { Button } from '@/components/common/Button'
import { FieldError } from '@/components/common/Field'
import { IconButton } from '@/components/common/IconButton'
import { LabeledCheckbox } from '@/components/common/LabeledCheckbox'
import { LeaveGuard } from '@/components/common/LeaveGuard'
import { Skeleton } from '@/components/common/Skeleton'
import { TextArea } from '@/components/common/TextArea'
import { TextField } from '@/components/common/TextField'
import { RichTextEditor } from '@/components/editor/RichTextEditor'
import { ErrorPage } from '@/components/error/ErrorPage'
import { PageBody } from '@/components/layout/PageBody'
import { ListMessage } from '@/components/list/ListMessage'
import {
  type ContentEntry,
  ContentRequestError,
  type ContentTranslation,
  loadEntry,
  loadTranslation,
  type OwnValues,
  parseEntry,
  useMutate,
} from '@/lib/content'
import {
  changesOf,
  type Draft,
  isSlug,
  missingIn,
  rolesOf,
  same,
} from '@/lib/content-draft'
import {
  accountName,
  accountNameQuery,
  type ContentConflict,
  type ContentDeletion,
  languageName,
  nativeName,
  withNames,
} from '@/lib/content-edit'
import { ImagePicker, useAltRequired } from '@/lib/images'
import { useLocale } from '@/lib/locale'
import { AlreadyMade, useNumbers } from '@/lib/make-once'
import type { RichText } from '@/lib/rich-text'
import { siteLanguagesQuery, siteQuery } from '@/lib/site'
import { dismissError, showToast } from '@/lib/toast'

import { ConfirmChanges } from './ConfirmChanges'
import { ConfirmEntries } from './ConfirmEntries'
import { ConflictCompare, type Difference } from './ConflictCompare'
import { ConflictNotice } from './ConflictNotice'
import { DeletedNotice } from './DeletedNotice'
import { pageEdits, useEditText } from './edit-text'
import { editorWords } from './editor-words'
import {
  asText,
  concreteSchema,
  type ContentFieldSchema,
  FieldEditor,
  isRequired,
  schemaType,
} from './FieldEditor'
import { ImageCard } from './ImageCard'
import { InfoRows } from './InfoRows'
import { LanguageTabs } from './LanguageTabs'
import { contentText } from './list-words'
import type { OwnEditor, OwnTools } from './own-editor'
import { SideCard } from './SideCard'
import { SlugDialog } from './SlugDialog'
import { UnpublishDialog } from './UnpublishDialog'

interface Translation {
  complete: boolean
  draft: Draft
  /** As it was loaded or saved last. */
  saved: ContentTranslation
}

interface SaveOptions {
  /** What to do with it once it is saved. */
  next?: 'ask' | 'publish'
  /** Answer to the question about the old address. */
  remember?: boolean
  /** Edits of others that the person chose to replace, by language. */
  shown?: Record<string, ContentConflict[]>
  /** The person knows that saving shows everything to visitors. */
  sure?: boolean
}

const draftOf = ({ fields, title }: Draft): Draft => ({ fields, title })

const changed = ({ complete, draft, saved }: Translation) =>
  complete !== saved.complete || !same(draft, draftOf(saved))

/** Whether someone has saved the entry since the screen has read it. */
const changedSince = (entry: ContentEntry, now: ContentEntry) =>
  now.own?.edit.revision !== entry.own?.edit.revision ||
  (['contentEdit', 'mediaEdit', 'slugEdit'] as const).some(
    (part) => now[part].revision !== entry[part].revision,
  )

/** What a request had that failed. The server may have saved all of it, or a part. */
interface Unsure {
  complete?: boolean
  draft?: Draft
  slug?: string
  values?: OwnValues
}

/**
 * `entry` with what the server has by now of a request that failed. Otherwise nobody
 * could take back what it saved without telling this page. The rest stays as it was, as
 * someone else may have changed it.
 */
const withArrived = (
  entry: ContentEntry,
  now: ContentEntry,
  sent: Unsure[],
): ContentEntry => {
  const theirs = now.own?.values ?? {}
  const isMine = (key: string) =>
    sent.some(
      ({ values }) => values && key in values && same(values[key], theirs[key]),
    )
  const arrived = Object.keys(theirs).filter(isMine)
  // One number counts the edits of all of them, also those of someone else.
  const isAllMine = Object.keys(theirs).every(
    (key) => same(theirs[key], entry.own?.values[key]) || isMine(key),
  )
  return {
    ...entry,
    ...(sent.some(({ draft }) => draft && same(draftOf(now), draft)) && {
      contentEdit: now.contentEdit,
      fields: now.fields,
      mediaEdit: now.mediaEdit,
      sourceRevision: now.sourceRevision,
      title: now.title,
    }),
    ...(sent.some(({ slug }) => slug === now.slug) && {
      oldSlugs: now.oldSlugs,
      slug: now.slug,
      slugEdit: now.slugEdit,
    }),
    ...(entry.own &&
      now.own &&
      arrived.length > 0 && {
        own: {
          ...entry.own,
          edit: isAllMine ? now.own.edit : entry.own.edit,
          values: {
            ...entry.own.values,
            ...Object.fromEntries(arrived.map((key) => [key, theirs[key]])),
          },
        },
      }),
  }
}

const goneAsNull = (cause: unknown) => {
  if (
    cause instanceof ContentRequestError &&
    [404, 410].includes(cause.status)
  ) {
    return null
  }
  throw cause
}

/** As the request has made it, before anyone else could change it. */
const asMade = (entry: ContentEntry): ContentEntry => ({
  ...entry,
  contentEdit: { ...entry.contentEdit, revision: 0 },
  mediaEdit: { ...entry.mediaEdit, revision: 0 },
  ...(entry.own && {
    own: { ...entry.own, edit: { ...entry.own.edit, revision: 0 } },
  }),
  slugEdit: { ...entry.slugEdit, revision: 0 },
})

/** The state of `now` with the content of `entry`, and the edits which that was from. */
const withContentOf = (
  entry: ContentEntry,
  now: ContentEntry,
): ContentEntry => ({
  ...now,
  contentEdit: entry.contentEdit,
  fields: entry.fields,
  mediaEdit: entry.mediaEdit,
  oldSlugs: entry.oldSlugs,
  own: now.own && { ...now.own, edit: entry.own?.edit ?? now.own.edit },
  slug: entry.slug,
  slugEdit: entry.slugEdit,
  sourceRevision: entry.sourceRevision,
  title: entry.title,
})

/** Writes one entry in every language. Figma: CT-06 (10:11693). */
export function ContentEditor({
  apiPath,
  defaultValue,
  id,
  label,
  labelKo,
  language = null,
  listAddress,
  onClose,
  onCreated,
  own,
  schema,
}: {
  apiPath: string
  defaultValue: Record<string, unknown>
  /** Null for a new entry. */
  id: string | null
  label: string
  labelKo?: string
  /** To begin with, if it is one of the others. */
  language?: string | null
  listAddress: string
  onClose: () => void
  onCreated: (id: string) => void
  /** For content that its plugin has its own API for. It has no slug. */
  own?: OwnEditor
  schema: ContentFieldSchema
}) {
  const locale = useLocale()
  const mutate = useMutate()
  const name = locale === 'ko' ? (labelKo ?? label) : label
  const listWords = own?.shared ?? contentText(locale, name)
  const { text: editText } = useEditText(own?.thing)
  const parse = own?.parse ?? parseEntry
  const roles = rolesOf(defaultValue)
  const site = useQuery(siteQuery).data
  const timeZone = site?.timeZone ?? 'Asia/Seoul'
  const codes = useQuery(siteLanguagesQuery).data
  const altRequired = useAltRequired()
  const needed = altRequired ? roles : { ...roles, alt: undefined }

  const blank: Draft = { fields: defaultValue, title: '' }
  const [entry, setEntry] = useState<ContentEntry | null>(null)
  const [values, setValues] = useState<OwnValues>(own?.initial ?? {})
  const [draft, setDraft] = useState<Draft>(blank)
  const [slug, setSlug] = useState('')
  const [removedSlugs, setRemovedSlugs] = useState<string[]>([])
  const [translations, setTranslations] = useState<Record<string, Translation>>(
    {},
  )
  const [openTab, setOpenTab] = useState<string | null>(null)
  const [errors, setErrors] = useState<Record<string, string>>({})
  const [busy, setBusy] = useState(false)
  const [failure, setFailure] = useState<unknown>(null)
  const [attempt, setAttempt] = useState(0)
  const [menuOpen, setMenuOpen] = useState(false)
  const [asking, setAsking] = useState<
    'changes' | 'delete' | 'slug' | 'unpublish' | null
  >(null)
  const [pending, setPending] = useState<SaveOptions>({})
  const [conflict, setConflict] = useState<{
    items: ContentConflict[]
    language: string
    latest?: Difference[]
  } | null>(null)
  const [deletion, setDeletion] = useState<ContentDeletion | null>(null)
  /** Whether a part of the plugin has something on its way. */
  const [waiting, setWaiting] = useState(false)
  /** Goes up when other texts take the place of those on the screen. */
  const [version, setVersion] = useState(0)
  const ownCards = useRef<HTMLDivElement>(null)
  // A second press while the first request is on its way does nothing.
  const sending = useRef(false)
  /** By language, all of them until one is answered. */
  const unsure = useRef<Record<string, Unsure[]>>({})
  const numbers = useNumbers()
  /** The button that stays, but loses the focus while nobody can press it. */
  const pressed = useRef<Element | null>(null)
  useEffect(() => {
    const button = pressed.current
    if (busy || !(button instanceof HTMLElement)) return
    pressed.current = null
    if (document.activeElement === document.body) button.focus()
  }, [busy])

  const words = { ...editorWords(locale, name), ...own?.words(entry, values) }
  const approval = own?.approval
  const review = entry?.own?.review
  const locked = review?.state === 'requested'
  const owner = codes?.[0] ?? site?.defaultLocale ?? 'ko'
  const languages = codes ?? [owner]
  const tab = openTab ?? owner
  const translation = tab === owner ? undefined : translations[tab]
  const shown = tab === owner ? draft : (translation?.draft ?? blank)
  const editorName = useQuery({
    ...accountNameQuery(entry?.updatedBy ?? ''),
    enabled: Boolean(entry),
  }).data
  const publisherName = useQuery({
    ...accountNameQuery(entry?.firstPublishedBy ?? ''),
    enabled: typeof entry?.firstPublishedBy === 'string',
  }).data

  const sharedImage = roles.image ? String(draft.fields[roles.image] ?? '') : ''
  const savedImage =
    roles.image && entry ? String(entry.fields[roles.image] ?? '') : ''
  const slugChanged = slug !== (entry?.slug ?? '')
  const dirty =
    slugChanged ||
    removedSlugs.length > 0 ||
    !same(values, entry?.own?.values ?? own?.initial ?? {}) ||
    !same(draft, entry ? draftOf(entry) : blank) ||
    Object.values(translations).some(changed)

  const show = (loaded: ContentEntry) => {
    setEntry(loaded)
    setDraft(draftOf(loaded))
    setSlug(loaded.slug)
    setRemovedSlugs([])
    setValues(loaded.own?.values ?? {})
  }

  const replace = (answer: unknown) => {
    const loaded = parse(answer)
    if (!loaded) return
    show(loaded)
    setTranslations({})
    setErrors({})
    setOpenTab(owner)
    setVersion((current) => current + 1)
  }

  const take = (language: string, saved: ContentTranslation) =>
    setTranslations((current) => ({
      ...current,
      [language]: { complete: saved.complete, draft: draftOf(saved), saved },
    }))

  useEffect(() => {
    if (id === null) return
    let cancelled = false
    Promise.all([
      loadEntry(apiPath, id, parse),
      // Someone may have removed the language, which is no reason to show nothing.
      language && loadTranslation(apiPath, id, language).catch(() => null),
    ]).then(
      ([loaded, translated]) => {
        if (cancelled) return
        show(loaded)
        if (language && translated) {
          take(language, translated)
          setOpenTab(language)
        }
      },
      (cause: unknown) => {
        if (!cancelled) setFailure(cause)
      },
    )
    return () => {
      cancelled = true
    }
  }, [apiPath, attempt, id, language, parse])

  const time = (value: string) =>
    new Intl.DateTimeFormat('sv-SE', {
      dateStyle: 'short',
      timeStyle: 'short',
      timeZone,
    }).format(new Date(value))
  const day = (value: string) => time(value).slice(0, 10)

  const open = async (language: string) => {
    setErrors({})
    if (language !== owner && !translations[language]) {
      const empty: ContentTranslation = {
        complete: false,
        fields: defaultValue,
        mediaChangedAt: null,
        revision: 0,
        sourceRevision: entry?.sourceRevision ?? 0,
        state: 'missing',
        textChangedAt: null,
        title: '',
        updatedAt: null,
        updatedBy: null,
      }
      try {
        take(
          language,
          entry ? await loadTranslation(apiPath, entry.id, language) : empty,
        )
      } catch (cause) {
        if (!(await explain(cause, language))) {
          showToast(words.loadFailed, 'error')
        }
        return
      }
    }
    setOpenTab(language)
  }

  const write = (next: Partial<Draft>) => {
    if (tab === owner) setDraft((current) => ({ ...current, ...next }))
    else {
      setTranslations((current) => ({
        ...current,
        [tab]: {
          ...current[tab],
          draft: { ...current[tab].draft, ...next },
        },
      }))
    }
  }
  const writeField = (field: string, value: unknown) => {
    write({ fields: { ...shown.fields, [field]: value } })
    clearError(field)
  }
  const clearError = (field: string) =>
    setErrors(({ [field]: _, ...others }) => others)

  const requestOf = (chosen: OwnValues) => own?.request?.(chosen) ?? chosen

  /** Shows the reasons below their fields and goes to the first one. */
  const refuse = (language: string, found: Record<string, string>) => {
    setOpenTab(language)
    setErrors(found)
    showToast(words.check(Object.keys(found).length), 'error')
    const order = ['title', 'slug', ...Object.keys(found)]
    const first = order.find((field) => found[field])
    // The tab may have to change first.
    requestAnimationFrame(() =>
      requestAnimationFrame(() => {
        const place = document.getElementById(
          first === roles.alt ? 'content-alt' : `content-${first}`,
        )
        const visible = (selector: string) =>
          [...(place?.querySelectorAll<HTMLElement>(selector) ?? [])].find(
            (found) => found.checkVisibility(),
          )
        const control =
          visible('[aria-invalid="true"]') ??
          visible('.ProseMirror, input:not([type="hidden"])') ??
          place
        control?.focus({ preventScroll: true })
        control?.scrollIntoView({ block: 'center' })
      }),
    )
  }

  const missingErrors = (names: string[]) =>
    Object.fromEntries(
      names.map((field) => [
        field,
        field === roles.alt
          ? words.altError
          : words.required(field, nativeName(owner)),
      ]),
    )

  const check = (next: SaveOptions['next']) => {
    const found: Record<string, string> = {}
    // What waits for an approval may be unfinished until then.
    if (next || (entry?.status === 'published' && !approval)) {
      Object.assign(found, missingErrors(missingIn(draft, needed)))
    }
    if (!own && !isSlug(slug)) {
      found.slug = slug ? words.slugError : words.slugMissing
    }
    if (Object.keys(found).length > 0) {
      refuse(owner, found)
      return false
    }
    for (const [language, { complete, draft: written }] of Object.entries(
      translations,
    )) {
      const missing = complete
        ? missingIn(withImage(written, sharedImage), needed)
        : []
      if (missing.length > 0) {
        refuse(
          language,
          Object.fromEntries(
            missing.map((field) => [field, words.completeError]),
          ),
        )
        return false
      }
    }
    // Shows a day that nobody can choose, while the last good one is still the value.
    const wrong =
      ownCards.current?.querySelector<HTMLInputElement>('input:invalid')
    if (wrong) {
      showToast(words.check(1), 'error')
      wrong.scrollIntoView({ block: 'center' })
      wrong.focus({ preventScroll: true })
      return false
    }
    return true
  }

  const withImage = (written: Draft, image: string): Draft =>
    roles.image
      ? {
          ...written,
          fields: { ...written.fields, [roles.image]: image || null },
        }
      : written

  /** True if a dialog or the fields explain the failure. */
  const explain = async (cause: unknown, language: string) => {
    if (!(cause instanceof ContentRequestError)) return false
    const { body } = cause
    if (body.code === 'EDIT_CONFLICT' && Array.isArray(body.conflicts)) {
      setConflict({
        items: await withNames(body.conflicts as ContentConflict[]),
        language,
      })
      return true
    }
    if (body.code === 'DELETED') {
      setDeletion({
        deletedAt: String(body.deletedAt),
        deletedBy: await accountName(String(body.deletedBy)),
        restorable: body.restorable === true,
      })
      return true
    }
    const refusal = own?.refusals(entry, values)[String(body.code)]
    if (refusal) {
      refuse(owner, { [refusal.value]: refusal.message })
      return true
    }
    const reason = own?.reasons?.[String(body.code)]
    if (reason) {
      showToast(reason, 'error')
      return true
    }
    if (body.code === 'DUPLICATE_SLUG') {
      refuse(owner, { slug: words.slugTaken })
      return true
    }
    if (body.code === 'OLD_SLUG') {
      refuse(owner, { slug: words.slugOldTaken(String(body.usedBy)) })
      return true
    }
    if (body.code === 'INCOMPLETE' && Array.isArray(body.missing)) {
      refuse(language, missingErrors(body.missing as string[]))
      return true
    }
    return false
  }

  const expect = (code: string, sent: Unsure) => {
    unsure.current[code] = [...(unsure.current[code] ?? []), sent]
  }

  const save = async (options: SaveOptions = {}) => {
    if (sending.current || !check(options.next)) return
    // It would cover the dialogs that ask.
    dismissError()
    if (entry?.own?.changed && !approval && !options.sure) {
      setPending(options)
      setAsking('changes')
      return
    }
    sending.current = true
    setBusy(true)
    // Which language a failure is about.
    let language = owner
    const revisionOf = (part: ContentConflict['part'], known?: number) =>
      options.shown?.[language]?.find((item) => item.part === part)?.edit
        .revision ?? known
    try {
      const make = async () => {
        expect(owner, { draft, slug: own ? undefined : slug, values })
        const place = own ? { ...own.place, ...requestOf(values) } : { slug }
        const body = { ...draft, ...place }
        const answer = await mutate<unknown>(apiPath, 'POST', body, numbers.now)
        numbers.next()
        return parse(answer)
      }
      let made: ContentEntry | null = null
      let before = entry
      if (!before) {
        setPending(options)
        try {
          made = await make()
        } catch (cause) {
          if (!(cause instanceof AlreadyMade)) throw cause
          // Only the answer to an earlier request got lost.
          const now = await loadEntry(apiPath, cause.id, parse).catch(
            goneAsNull,
          )
          if (now) {
            before = asMade(now)
            setEntry(before)
          } else {
            // Someone has deleted it since.
            unsure.current = {}
            numbers.next()
            made = await make()
          }
        }
      }
      const sentBefore = before && unsure.current[owner]
      const latest =
        before && sentBefore && (await loadEntry(apiPath, before.id, parse))
      const known =
        before && latest && sentBefore
          ? withArrived(before, latest, sentBefore)
          : before
      // The question below is about the address that visitors know.
      if (before && known && known.slug !== before.slug) {
        const { oldSlugs, slug: moved, slugEdit } = known
        setEntry({ ...before, oldSlugs, slug: moved, slugEdit })
      }
      const isMoved = slug !== (known?.slug ?? '')
      if (
        known?.status === 'published' &&
        isMoved &&
        options.remember === undefined
      ) {
        setPending(options)
        setAsking('slug')
        return
      }
      setAsking(null)
      setConflict(null)
      setPending(options)
      if (options.next === 'ask') pressed.current = document.activeElement
      let current = made ?? known
      if (!made && current) {
        const saved = current.own?.values
        const chosen = Object.fromEntries(
          Object.entries(values).filter(
            ([key, value]) => !same(value, saved?.[key]),
          ),
        )
        const changes = {
          ...changesOf(draft, current, roles),
          ...requestOf(chosen),
          ...(isMoved && { rememberOldSlug: options.remember, slug }),
          ...(removedSlugs.length > 0 && {
            oldSlugs: current.oldSlugs
              .map((old) => old.slug)
              .filter((old) => !removedSlugs.includes(old)),
          }),
        }
        if (Object.keys(changes).length > 0) {
          expect(owner, {
            draft,
            slug: own ? undefined : slug,
            values: chosen,
          })
          current = parse(
            await mutate<unknown>(`${apiPath}/${current.id}`, 'PUT', {
              ...changes,
              base: {
                content: revisionOf('content', current.contentEdit.revision),
                media: revisionOf('media', current.mediaEdit.revision),
                ...(current.own
                  ? {
                      options: revisionOf('options', current.own.edit.revision),
                    }
                  : { slug: revisionOf('slug', current.slugEdit.revision) }),
              },
            }),
          )
        } else if (latest) current = latest
      }
      if (!current) throw new Error('The server returned invalid content data.')
      delete unsure.current[owner]
      show(current)
      const { id: savedId, sourceRevision } = current
      // The original that this person has just saved is not news to them,
      // unless someone else has saved in between.
      const isOwn = ({ saved }: Translation) =>
        !before ||
        !known ||
        (saved.sourceRevision === before.sourceRevision &&
          sourceRevision <= known.sourceRevision + 1)
      // Also if saving one of them fails.
      setTranslations((all) =>
        Object.fromEntries(
          Object.entries(all).map(([code, one]) => [
            code,
            isOwn(one)
              ? { ...one, saved: { ...one.saved, sourceRevision } }
              : one,
          ]),
        ),
      )

      let changedAgain = false
      for (const [code, opened] of Object.entries(translations)) {
        language = code
        const sent = unsure.current[code]
        const now = sent && (await loadTranslation(apiPath, savedId, code))
        const arrived =
          now &&
          sent.some(
            (one) =>
              now.complete === one.complete && same(draftOf(now), one.draft),
          )
        const item = arrived ? { ...opened, saved: now } : opened
        const looked = code === tab && item.saved.state === 'outdated'
        if (!changed(item) && !looked) {
          if (arrived) take(code, now)
          continue
        }
        expect(code, { complete: item.complete, draft: item.draft })
        const saved = await mutate<ContentTranslation>(
          `${apiPath}/${current.id}/translations/${code}`,
          'PUT',
          {
            ...withImage(
              item.draft,
              roles.image ? String(current.fields[roles.image] ?? '') : '',
            ),
            complete: item.complete,
            revision: revisionOf('content', item.saved.revision),
            sourceRevision: isOwn(opened)
              ? sourceRevision
              : item.saved.sourceRevision,
          },
        )
        delete unsure.current[code]
        take(code, saved)
        if (saved.textChangedAt || saved.mediaChangedAt) {
          changedAgain = true
          setOpenTab(code)
        }
      }
      language = owner

      if (options.next) {
        const step = options.next === 'ask' ? 'review' : 'publish'
        const done = parse(
          await mutate<unknown>(`${apiPath}/${current.id}/${step}`, 'POST'),
        )
        if (done) show(done)
      }
      if (changedAgain) {
        show(await loadEntry(apiPath, current.id, parse))
        showToast(words.savedButChanged(nativeName(owner)), 'info')
      } else if (options.next) {
        showToast(
          options.next === 'ask' && approval ? approval.asked : words.published,
        )
        if (!before) onCreated(current.id)
      } else {
        showToast(words.saved)
        onClose()
      }
    } catch (cause) {
      if (!(await explain(cause, language))) showToast(words.failed, 'error')
    } finally {
      sending.current = false
      setBusy(false)
    }
  }

  const compare = async () => {
    if (!conflict || !entry) return
    const { items, language } = conflict
    try {
      const mine =
        language === owner ? draft : (translations[language]?.draft ?? blank)
      let latest: Draft & Pick<Partial<ContentEntry>, 'own' | 'slug'>
      let edits: ContentConflict[]
      if (language === owner) {
        const loaded = await loadEntry(apiPath, entry.id, parse)
        latest = loaded
        const byPart = {
          content: loaded.contentEdit,
          media: loaded.mediaEdit,
          options: loaded.own?.edit ?? loaded.contentEdit,
          slug: loaded.slugEdit,
        }
        edits = items.map(({ part }) => ({ edit: byPart[part], part }))
      } else {
        const loaded = await loadTranslation(apiPath, entry.id, language)
        latest = loaded
        edits = [
          {
            edit: {
              editedAt: loaded.updatedAt,
              editedBy: loaded.updatedBy,
              revision: loaded.revision,
            },
            part: 'content',
          },
        ]
      }
      const theirValues = own?.describe(latest.own?.values ?? values)
      const all: Difference[] = [
        {
          label: words.label('title'),
          latest: latest.title,
          mine: mine.title,
          part: 'content',
        },
        {
          label: words.label('slug'),
          latest: latest.slug ?? slug,
          mine: slug,
          part: 'slug',
        },
        ...Object.keys(defaultValue).map((field): Difference => ({
          image: field === roles.image,
          label:
            field === roles.image
              ? words.image
              : field === roles.alt
                ? words.alt
                : words.label(field),
          latest: asText(latest.fields[field]),
          mine: asText(mine.fields[field]),
          part: field === roles.image ? 'media' : 'content',
        })),
        ...(own?.describe(values) ?? []).map(
          ({ label: called, value }, index): Difference => ({
            label: called,
            latest: theirValues?.[index].value ?? '',
            mine: value,
            part: 'options',
          }),
        ),
      ]
      setConflict({
        // The comparison names the edits that it shows, not the ones before.
        items: await withNames(edits),
        language,
        latest: all.filter(
          ({ latest: theirs, mine: own, part }) =>
            theirs !== own && items.some((item) => item.part === part),
        ),
      })
    } catch (cause) {
      setConflict(null)
      if (!(await explain(cause, language))) {
        showToast(words.loadFailed, 'error')
      }
    }
  }
  const saveAnyway = () => {
    if (!conflict) return
    void save({
      ...pending,
      shown: { ...pending.shown, [conflict.language]: conflict.items },
    })
  }

  const unpublish = async () => {
    if (!entry || sending.current) return
    setAsking(null)
    sending.current = true
    setBusy(true)
    try {
      const others = changedSince(
        entry,
        await loadEntry(apiPath, entry.id, parse),
      )
      const answer = await mutate<unknown>(
        `${apiPath}/${entry.id}/unpublish`,
        'POST',
      )
      const saved = parse(answer)
      const renewed = others && !dirty
      if (renewed) replace(answer)
      // What is being written stays on the screen. If someone else has changed the entry
      // as well, saving has to tell, so what the screen began with stays too.
      else if (saved) setEntry(others ? withContentOf(entry, saved) : saved)
      // The rest is as the server has it now, such as no planned time any more.
      const [before, after] = [entry.own?.values, saved?.own?.values]
      if (!renewed && before && after) {
        setValues((current) =>
          Object.fromEntries(
            Object.entries(current).map(([name, value]) => [
              name,
              same(value, before[name]) ? after[name] : value,
            ]),
          ),
        )
      }
      showToast(words.unpublished)
    } catch (cause) {
      if (!(await explain(cause, owner))) {
        showToast(words.unpublishFailed, 'error')
      }
    } finally {
      sending.current = false
      setBusy(false)
    }
  }

  /** Takes the request back. What was written stays. */
  const cancelRequest = async () => {
    if (!entry || !approval || sending.current) return
    pressed.current = document.activeElement
    sending.current = true
    setBusy(true)
    try {
      replace(await mutate<unknown>(`${apiPath}/${entry.id}/review`, 'DELETE'))
      showToast(approval.cancelled)
    } catch (cause) {
      const explained = await explain(cause, owner)
      if (!explained) showToast(approval.cancelFailed, 'error')
      else if (cause instanceof ContentRequestError && cause.status === 409) {
        // Someone has decided in the meantime.
        const loaded = await loadEntry(apiPath, entry.id, parse).catch(
          () => null,
        )
        if (loaded) {
          show(loaded)
          setVersion((current) => current + 1)
        }
      }
    } finally {
      sending.current = false
      setBusy(false)
    }
  }

  const remove = async () => {
    if (!entry || sending.current) return
    setAsking(null)
    sending.current = true
    setBusy(true)
    try {
      await mutate<unknown>(`${apiPath}/${entry.id}`, 'DELETE')
      showToast(words.deleted)
      onClose()
    } catch (cause) {
      if (!(await explain(cause, owner))) {
        showToast(words.deleteFailed, 'error')
      }
    } finally {
      sending.current = false
      setBusy(false)
    }
  }

  const back = { href: listAddress, label: words.back }
  if (
    failure instanceof ContentRequestError &&
    (failure.status === 404 || failure.status === 410)
  ) {
    return <ErrorPage kind="missing" />
  }
  if (failure instanceof ContentRequestError && failure.status === 403) {
    return <ErrorPage kind="forbidden" />
  }
  if (id !== null && !entry) {
    return (
      <PageBody back={back} narrow title={name}>
        <Box
          bg="$containerBackground"
          border="solid 1px $borderLight"
          borderRadius="12px"
          p={failure ? '0' : '24px'}
        >
          {failure ? (
            <ListMessage
              failed
              icon={<WifiSlashIcon size={24} />}
              title={words.loadFailed}
            >
              <Button
                icon={
                  <ArrowCounterClockwiseIcon aria-hidden="true" size={20} />
                }
                onClick={() => {
                  setFailure(null)
                  setAttempt((current) => current + 1)
                }}
                variant="secondary"
              >
                {words.retry}
              </Button>
            </ListMessage>
          ) : (
            <Skeleton height="12px" width="320px" />
          )}
        </Box>
      </PageBody>
    )
  }

  const seenEdits = conflict
    ? pageEdits(
        conflict.items,
        languageName(conflict.language, locale),
        editText,
      )
    : []
  const live = entry?.status === 'published'
  const status =
    own && entry
      ? own.statusOf(entry)
      : {
          label: listWords.statuses[entry?.status ?? 'draft'],
          tone: live ? ('success' as const) : ('neutral' as const),
        }
  const states = Object.fromEntries(
    entry?.languages.map((item) => [item.locale, item.state]) ?? [],
  )
  const texts = Object.keys(defaultValue).filter(
    (field) =>
      typeof defaultValue[field] === 'string' &&
      field !== roles.alt &&
      !concreteSchema(schema.properties?.[field] ?? {}).enum,
  )
  const others = Object.entries(schema.properties ?? {}).filter(
    ([field, value]) =>
      field !== roles.image &&
      field !== roles.alt &&
      !texts.includes(field) &&
      !roles.rich.includes(field) &&
      Boolean(schemaType(concreteSchema(value)) || value.enum),
  )
  const saved = translation?.saved
  const changedAt =
    saved?.textChangedAt && saved.mediaChangedAt
      ? [saved.textChangedAt, saved.mediaChangedAt].toSorted().at(-1)
      : (saved?.textChangedAt ?? saved?.mediaChangedAt)
  // Without images on this screen a new one is a change like any other.
  const imageChanged = Boolean(ImagePicker && saved?.mediaChangedAt)
  const textChanged = Boolean(saved?.textChangedAt) || !imageChanged
  const canComplete =
    translation !== undefined &&
    missingIn(withImage(translation.draft, sharedImage), needed).length === 0

  const translationCard = translation && (
    <SideCard title={words.translation(nativeName(tab))}>
      <VStack gap="8px">
        <Flex>
          <LabeledCheckbox
            checked={translation.complete}
            disabled={locked || (!translation.complete && !canComplete)}
            onChange={(complete) =>
              setTranslations((current) => ({
                ...current,
                [tab]: { ...current[tab], complete },
              }))
            }
          >
            {words.complete}
          </LabeledCheckbox>
        </Flex>
        <Text color="$caption" typography="caption" wordBreak="keep-all">
          {translation.complete || canComplete
            ? words.completeHelp
            : words.completeLocked(altRequired && Boolean(sharedImage))}
        </Text>
      </VStack>
    </SideCard>
  )

  const ownTools: OwnTools = {
    change: (next) => {
      const from = (current: OwnValues) =>
        typeof next === 'function' ? next(current) : next
      setValues((current) => ({ ...current, ...from(current) }))
      Object.keys(from(values)).forEach(clearError)
    },
    editor: editorName,
    entry,
    errors,
    locked,
    replace,
    values,
    wait: setWaiting,
  }

  const changes = entry && own?.changesOf?.(entry)
  const question =
    entry && own?.confirmChanges?.(entry, editorName ?? entry.updatedBy)
  const saveButton = !locked && (
    <Button
      disabled={busy || waiting}
      onClick={() => void save()}
      variant={live && !approval ? 'primary' : 'secondary'}
    >
      {words.save}
    </Button>
  )
  const unpublishButton = live && (
    <Button
      disabled={busy}
      onClick={() => setAsking('unpublish')}
      variant="secondary"
    >
      {words.unpublish}
    </Button>
  )
  const publishButton = approval ? (
    locked ? (
      <Button
        disabled={busy}
        onClick={() => void cancelRequest()}
        variant="secondary"
      >
        {approval.cancel}
      </Button>
    ) : (
      <Button
        // There is nothing to approve while visitors see everything.
        disabled={busy || waiting || (live && !changes && !dirty)}
        onClick={() => void save({ next: 'ask' })}
      >
        {review ? approval.askAgain : approval.ask}
      </Button>
    )
  ) : (
    !live && (
      <Button
        disabled={busy || waiting}
        onClick={() => void save({ next: 'publish' })}
      >
        {words.publish}
      </Button>
    )
  )
  // Two buttons fit at the bottom of a small screen. The others are in the menu.
  const unpublishBelow = !approval || locked
  const menuActions =
    entry && !locked
      ? [
          ...(live && !unpublishBelow
            ? [
                {
                  disabled: busy,
                  icon: <ArrowLineDownIcon size={16} />,
                  label: words.unpublish,
                  onSelect: () => setAsking('unpublish'),
                },
              ]
            : []),
          {
            danger: true,
            disabled: busy,
            icon: <TrashIcon size={16} />,
            label: listWords.delete,
            onSelect: () => setAsking('delete'),
          },
        ]
      : []

  return (
    <PageBody
      action={
        <>
          <Flex display={['none', 'flex']} flexShrink={0} gap="16px">
            {entry && !locked && (
              <Button
                disabled={busy}
                icon={
                  <Flex color="$caption">
                    <TrashIcon aria-hidden="true" size={20} />
                  </Flex>
                }
                onClick={() => setAsking('delete')}
                variant="secondary"
              >
                {listWords.delete}
              </Button>
            )}
            {unpublishButton}
            {saveButton}
            {publishButton}
          </Flex>
          {menuActions.length > 0 && (
            <>
              <Box
                display={['block', 'none']}
                selectors={{ '& > button': { px: '13px' } }}
              >
                <Button
                  aria-haspopup="dialog"
                  aria-label={words.menu}
                  onClick={() => setMenuOpen(true)}
                  variant="secondary"
                >
                  <DotsThreeVerticalIcon aria-hidden="true" size={20} />
                </Button>
              </Box>
              <ActionSheet
                actions={menuActions}
                label={words.menu}
                onClose={() => setMenuOpen(false)}
                open={menuOpen}
              />
            </>
          )}
        </>
      }
      back={back}
      badge={
        entry && (
          <Flex flexWrap="wrap" gap={['6px', '12px']}>
            <Badge tone={status.tone}>{status.label}</Badge>
            {changes && <Badge tone={changes.tone}>{changes.label}</Badge>}
          </Flex>
        )
      }
      title={entry ? (saved ?? entry).title || listWords.untitled : words.new}
    >
      {(dirty || waiting) && !busy && <LeaveGuard />}
      {languages.length > 1 && (
        <LanguageTabs
          label={words.languages}
          onChange={(language) => void open(language)}
          states={listWords.states}
          tabs={languages.map((code) => ({
            locale: code,
            state: states[code] ?? 'missing',
          }))}
          value={tab}
        />
      )}
      {entry && own?.notice?.(entry)}
      {saved && changedAt && (
        <Alert
          description={
            textChanged && imageChanged
              ? words.sourceAndImageNote(time(changedAt), nativeName(tab))
              : textChanged
                ? words.sourceChangedNote(time(changedAt))
                : words.imageAddedNote(time(changedAt), nativeName(tab))
          }
          title={
            textChanged && imageChanged
              ? words.sourceAndImage(nativeName(owner))
              : textChanged
                ? words.sourceChanged(nativeName(owner))
                : words.imageAdded
          }
          tone="warning"
        />
      )}
      <Grid
        alignItems="start"
        gap={['16px', '24px']}
        gridTemplateColumns={['minmax(0, 1fr)', null, 'minmax(0, 1fr) 360px']}
      >
        <VStack
          bg="$containerBackground"
          border="solid 1px $borderLight"
          borderRadius="12px"
          gap="20px"
          p={['16px', '24px']}
        >
          <TextField
            disabled={locked}
            error={errors.title}
            id="content-title"
            label={words.label('title')}
            onChange={(event) => {
              write({ title: event.target.value })
              clearError('title')
            }}
            placeholder={words.placeholders.title}
            value={shown.title}
          />
          {!own && (
            <TextField
              error={errors.slug}
              help={
                tab === owner
                  ? languages.length > 1
                    ? `${words.slugHelp} ${words.slugShared}`
                    : words.slugHelp
                  : words.slugElsewhere(nativeName(owner))
              }
              id="content-slug"
              label={words.label('slug')}
              onChange={(event) => {
                setSlug(event.target.value.replace(/^\//, ''))
                clearError('slug')
              }}
              placeholder={words.placeholders.slug}
              readOnly={tab !== owner}
              value={slug && `/${slug}`}
            />
          )}
          {texts.map((field) => (
            <TextArea
              key={field}
              error={errors[field]}
              id={`content-${field}`}
              label={words.label(field)}
              maxLength={field === 'excerpt' ? 240 : undefined}
              onChange={(value) => writeField(field, value)}
              optional={words.optional}
              placeholder={words.placeholders[field]}
              value={String(shown.fields[field] ?? '')}
            />
          ))}
          {roles.rich.map((field) => (
            <VStack
              // The editor reads its text once.
              key={[tab, field, version, locked].join()}
              gap="8px"
              id={`content-${field}`}
            >
              <Text
                color="$title"
                id={`content-${field}-label`}
                typography="body600"
              >
                {words.label(field)}
              </Text>
              <RichTextEditor
                describedBy={`content-${field}-error`}
                disabled={locked}
                invalid={Boolean(errors[field])}
                labelledBy={`content-${field}-label`}
                onChange={(value) => writeField(field, value)}
                placeholder={words.placeholders[field]}
                suggestAlt={tab === owner}
                value={shown.fields[field] as RichText}
              />
              {errors[field] && (
                <FieldError id={`content-${field}`}>{errors[field]}</FieldError>
              )}
            </VStack>
          ))}
          {others.map(([field, value]) => (
            <FieldEditor
              key={`${tab}-${field}`}
              name={field}
              onChange={(next) => writeField(field, next)}
              required={isRequired(schema, field)}
              schema={value}
              value={shown.fields[field]}
            />
          ))}
          {own?.fields?.(ownTools)}
        </VStack>

        <VStack gap={['16px', '24px']}>
          {translationCard}
          {own ? (
            <Box ref={ownCards} display="contents">
              {own.cards(ownTools)}
            </Box>
          ) : (
            <SideCard title={words.info}>
              <InfoRows
                rows={[
                  [
                    words.status,
                    <Flex key="status">
                      <Badge tone={status.tone}>{status.label}</Badge>
                    </Flex>,
                  ],
                  [
                    words.last,
                    entry
                      ? [time(entry.updatedAt), editorName]
                          .filter(Boolean)
                          .join(' · ')
                      : words.notSaved,
                  ],
                  [
                    words.first,
                    entry?.firstPublishedAt
                      ? [time(entry.firstPublishedAt), publisherName]
                          .filter(Boolean)
                          .join(' · ')
                      : words.draftOnly,
                  ],
                ]}
              />
            </SideCard>
          )}
          {entry && entry.oldSlugs.length > removedSlugs.length && (
            <SideCard help={words.oldSlugsHelp} title={words.oldSlugs}>
              <VStack as="ul" listStyle="none" m="0" p="0">
                {entry.oldSlugs
                  .filter((old) => !removedSlugs.includes(old.slug))
                  .toReversed()
                  .map((old, index) => (
                    <Flex
                      key={old.slug}
                      alignItems="center"
                      as="li"
                      borderTop={index ? 'solid 1px $borderLight' : 'none'}
                      gap="8px"
                      py="8px"
                    >
                      <VStack flex="1" gap="2px" minW="0">
                        <Text
                          color="$text"
                          overflowWrap="anywhere"
                          typography="body"
                        >
                          /{old.slug}
                        </Text>
                        <Text color="$caption" typography="caption">
                          {words.oldSlugUntil(day(old.usedUntil))}
                        </Text>
                      </VStack>
                      <IconButton
                        aria-label={words.removeOldSlug(`/${old.slug}`)}
                        onClick={() =>
                          setRemovedSlugs((current) => [...current, old.slug])
                        }
                      >
                        <XIcon aria-hidden="true" size={20} />
                      </IconButton>
                    </Flex>
                  ))}
              </VStack>
            </SideCard>
          )}
          {ImagePicker && roles.image && roles.alt && (
            <ImageCard
              key={tab}
              alt={String(shown.fields[roles.alt] ?? '')}
              altError={errors[roles.alt]}
              altRequired={altRequired}
              clears={
                tab === owner &&
                languages.length > 1 &&
                Boolean(savedImage) &&
                sharedImage !== savedImage
              }
              disabled={locked}
              image={sharedImage}
              onAlt={(value) => roles.alt && writeField(roles.alt, value)}
              onImage={
                tab === owner
                  ? (image, alt) => {
                      if (!roles.image || !roles.alt) return
                      write({
                        fields: {
                          ...draft.fields,
                          [roles.alt]: alt,
                          [roles.image]: image,
                        },
                      })
                      clearError(roles.alt)
                    }
                  : undefined
              }
              owner={owner}
              words={words}
            />
          )}
        </VStack>
      </Grid>

      <BottomBar>
        {unpublishBelow && unpublishButton}
        {saveButton}
        {publishButton}
      </BottomBar>

      {asking === 'delete' && entry && (
        <ConfirmEntries
          action="delete"
          effect={own?.deletionEffect(entry)}
          entries={[entry]}
          onClose={() => setAsking(null)}
          onConfirm={() => void remove()}
          text={listWords}
        />
      )}
      {asking === 'changes' && question && (
        <ConfirmChanges
          cancel={listWords.cancel}
          onClose={() => setAsking(null)}
          onConfirm={() => void save({ ...pending, sure: true })}
          question={question}
        />
      )}
      {asking === 'unpublish' && (
        <UnpublishDialog
          name={
            changes && entry ? entry.title || listWords.untitled : undefined
          }
          onClose={() => setAsking(null)}
          onConfirm={() => void unpublish()}
          words={words}
        />
      )}
      {asking === 'slug' && entry && (
        <SlugDialog
          from={entry.slug}
          onClose={() => setAsking(null)}
          onSave={(remember) => void save({ ...pending, remember })}
          to={slug}
          words={words}
        />
      )}
      {conflict && !conflict.latest && (
        <ConflictNotice
          edits={seenEdits}
          onClose={() => setConflict(null)}
          onSave={saveAnyway}
          onShow={() => void compare()}
          text={editText}
        />
      )}
      {conflict?.latest && (
        <ConflictCompare
          differences={conflict.latest}
          edits={seenEdits}
          onClose={() => setConflict(null)}
          onSave={saveAnyway}
          text={editText}
        />
      )}
      {deletion && (
        <DeletedNotice
          deletion={deletion}
          onClose={() => setDeletion(null)}
          onLeave={onClose}
          text={editText}
        />
      )}
    </PageBody>
  )
}
