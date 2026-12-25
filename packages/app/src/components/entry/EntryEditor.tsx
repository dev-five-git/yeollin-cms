'use client'

import { Box, Flex, Grid, Text, VStack } from '@devup-ui/react'
import { ArrowCounterClockwiseIcon } from '@phosphor-icons/react/dist/ssr/ArrowCounterClockwise'
import { DotsThreeVerticalIcon } from '@phosphor-icons/react/dist/ssr/DotsThreeVertical'
import { TrashIcon } from '@phosphor-icons/react/dist/ssr/Trash'
import { WifiSlashIcon } from '@phosphor-icons/react/dist/ssr/WifiSlash'
import { useQuery, useQueryClient } from '@tanstack/react-query'
import {
  type ReactNode,
  useEffect,
  useEffectEvent,
  useRef,
  useState,
} from 'react'

import { ActionSheet } from '@/components/common/ActionSheet'
import { Alert } from '@/components/common/Alert'
import { BottomBar } from '@/components/common/BottomBar'
import { Button } from '@/components/common/Button'
import { LabeledCheckbox } from '@/components/common/LabeledCheckbox'
import { LeaveGuard } from '@/components/common/LeaveGuard'
import { Skeleton } from '@/components/common/Skeleton'
import {
  ConflictCompare,
  type Difference,
} from '@/components/content/ConflictCompare'
import { ConflictNotice } from '@/components/content/ConflictNotice'
import { DeletedNotice } from '@/components/content/DeletedNotice'
import { useEditText } from '@/components/content/edit-text'
import { editorWords } from '@/components/content/editor-words'
import { LanguageTabs } from '@/components/content/LanguageTabs'
import { contentText, particle } from '@/components/content/list-words'
import { SideCard } from '@/components/content/SideCard'
import { ErrorPage } from '@/components/error/ErrorPage'
import { PageBody } from '@/components/layout/PageBody'
import { ListMessage } from '@/components/list/ListMessage'
import {
  type ContentEntry,
  ContentRequestError,
  type ContentTranslation,
  forgetLists,
  type LanguageState,
} from '@/lib/content'
import { same } from '@/lib/content-draft'
import {
  accountName,
  type ContentConflict,
  type ContentDeletion,
  type ContentEdit,
  languageName,
  nativeName,
  withNames,
} from '@/lib/content-edit'
import { timeAt } from '@/lib/days'
import { useLocale } from '@/lib/locale'
import { AlreadyMade, useNumbers } from '@/lib/make-once'
import { siteLanguagesQuery, siteQuery } from '@/lib/site'
import { dismissError, showToast } from '@/lib/toast'

import { DeleteEntry } from './DeleteEntry'
import type { EntryText } from './entry-text'
import { type EntryRequest, SavedInPart } from './request'

export type Errors = Record<string, string>

/** Something that people write in every language of the site, without drafts. */
export interface EntryItem {
  contentEdit: ContentEdit
  id: string
  languages: ContentEntry['languages']
  optionsEdit: ContentEdit
  sourceRevision: number
  updatedAt: string
  /** Username. */
  updatedBy: string
}

/** What the fields of one language get. */
export interface FieldsProps<Written> {
  /** Whether this translation is not saved yet, so that it has what it began with. */
  begun: boolean
  errors: Errors
  /** The language of the tab in its own words, if it is not the default one. */
  language?: string
  /** Notes that the image is another one than its description was written for. */
  onReplaced: (replaced: boolean) => void
  /** The default language in its own words. */
  owner: string
  /** Whether people can only read this language. */
  readOnly: boolean
  replaced: boolean
  /** What the server has in this language. */
  saved?: Written
  /** What the default language has on the screen, for the others. */
  source?: Written
  /** Changes when the fields start with something else, as for formatted text. */
  version: string
  write: (next: Partial<Written>) => void
  written: Written
}

/** What every language shares, beside the fields. */
export interface SharedProps<Shared> {
  errors: Errors
  /** Left out in the tabs of the other languages, which only show it. */
  onChange?: (next: Partial<Shared>) => void
  /** The language whose tab can change it, in its own words. */
  owner: string
  /** Whether people can only read the open tab. */
  readOnly: boolean
  values: Shared
}

/** What the screen around the fields can do with them. */
export interface Editing<Item, Shared> {
  /** Sends something that applies at once. What is being written stays. */
  apply: (
    request: [path: string, method: string],
    done: (answer: Item) => string,
    failed: string,
  ) => Promise<void>
  busy: boolean
  /** Whether everything can be saved. If not, it shows why. */
  check: () => boolean
  /** Whether something is not saved yet. */
  dirty: boolean
  /** True if a dialog or the fields explain the failure. */
  explain: (cause: unknown) => Promise<boolean>
  /** Languages that visitors do not get yet, and will once this is saved. */
  finishing: string[]
  /** Nothing while it is new. */
  item: Item | null
  /** Whether people can only read the open tab. */
  readOnly: boolean
  /** Goes to the notice above the fields, which has the ID `<id>-notice`. */
  readNotice: () => void
  /** Shows what is wrong in the default language. */
  refuse: (errors: Errors) => void
  /** `after` answers whether there is nothing left to do here. */
  save: (after?: (saved: Item) => Promise<boolean>) => void
  /** Begins again with this one. */
  show: (item: Item) => void
  /** Languages that nobody has finished yet once this is saved. */
  unfinished: string[]
  values: Shared
}

/** What a new one begins with, in every language. */
export interface Origin<Item> {
  item: Item
  load: (locale: string) => Promise<ContentTranslation>
}

/** Why the server has not saved something. */
export interface Refusal<Shared> {
  /** What to show below the fields. Without any, people already know. */
  errors: Errors
  /** What cannot stay as someone has chosen it. */
  shared?: Partial<Shared>
}

/** A kind of thing that people write with this editor. */
export interface EntryKind<
  Item extends EntryItem,
  Written extends object,
  Shared extends object,
> {
  /** What applies at once, whatever else someone is writing. */
  atOnce?: (now: Item) => Partial<Item>
  /** What a new one has to begin with. */
  begin: Shared
  blank: Written
  /** What the server calls `Written`. */
  bodyOf: (written: Written) => object
  /** Other errors that a change settles. */
  clears?: (next: Partial<Written>) => string[]
  /** Everything that two people can have different. */
  differences: (
    mine: { shared: Shared; written: Written },
    latest: { shared: Shared; written: Written },
  ) => Difference[]
  /** What only a new one is sent with. */
  extra?: object
  /** What a code of the server means for the default language, if it is a known one. */
  failure?: (
    code: string,
  ) => Promise<Refusal<Shared> | undefined> | Refusal<Shared> | undefined
  /** Begins the IDs of the fields. */
  id: string
  /** Whether visitors can see it. */
  isShown: (item: Item) => boolean
  /** Why nobody can declare the translation complete yet. */
  locked: (written: Written) => string | undefined
  nameOf: (item: Item) => string
  noun: Record<'en' | 'ko', string>
  /** Names of the fields, in the order in which they are on the page. */
  order: string[]
  /** Where to go for an error, if that is not the field of the same name. */
  placeOf?: Record<string, string>
  /** Fields and messages, by what the server misses. */
  reasons: Record<string, readonly [string, string]>
  request: EntryRequest
  /** Instead of the usual words, if translations are out of date since then. */
  savedNote?: (outdated: string[]) => string | undefined
  /** Other errors that a change of what all languages share settles. */
  settles?: (next: Partial<Shared>) => string[]
  sharedOf: (item: Item) => Shared
  /** Before deleting one, whether to tell first that the site has it. */
  shownFirst?: boolean
  /** That the default language has changed since the translation. */
  sourceTitle: (owner: string) => string
  text: EntryText
  /** Around the translation into one language, instead of `text`. */
  textIn?: (language: string) => EntryText
  writtenOf: (item: ContentTranslation | Item) => Written
  /** In the default language, with what all of them share. */
  wrong: (written: Written, shared: Shared) => Errors
  /** In another language, which needs everything once it is complete. */
  wrongIn: (written: Written, complete: boolean) => Errors
}

interface Translation<Written> {
  complete: boolean
  /** As it was loaded or saved last. */
  saved: ContentTranslation
  written: Written
}

/** What a request had that failed. The server may have saved all of it, or a part. */
interface Unsure<Written, Shared> {
  complete?: boolean
  shared?: Partial<Shared>
  written?: Written
}

const NOT_WRITTEN: Omit<ContentTranslation, 'fields'> = {
  complete: false,
  mediaChangedAt: null,
  revision: 0,
  sourceRevision: 0,
  state: 'missing',
  textChangedAt: null,
  title: '',
  updatedAt: null,
  updatedBy: null,
}

/** Something of the screen around the fields. */
function Part<Item, Shared>({
  editing,
  of,
}: {
  editing: Editing<Item, Shared>
  of: (editing: Editing<Item, Shared>) => ReactNode
}) {
  return of(editing)
}

/** Goes there once the page shows what has changed. */
const afterRender = (go: () => void) =>
  requestAnimationFrame(() => requestAnimationFrame(go))

/** Writes something in every language of the site. Figma: CT-08 (10:30650). */
export function EntryEditor<
  Item extends EntryItem,
  Written extends object,
  Shared extends object,
>({
  above,
  aside,
  badge,
  buttons,
  dialogs,
  fields: renderFields,
  frozen,
  id,
  kind,
  language,
  listAddress,
  newBadge,
  newTitle,
  onAsk,
  onClose,
  origin,
  removable = true,
  shared: renderShared,
  top,
  translate,
}: {
  /** What people have to know about what is saved, above the fields. */
  above?: (item: Item, saved: Written) => ReactNode
  /** Below the cards beside the fields. */
  aside?: ReactNode
  badge: (item: Item) => ReactNode
  /** Between the ones that delete and save it. */
  buttons?: (editing: Editing<Item, Shared>) => ReactNode
  dialogs?: (editing: Editing<Item, Shared>) => ReactNode
  fields: (props: FieldsProps<Written>) => ReactNode
  /** Languages that people can only read, by how far each one is. */
  frozen?: (locale: string, state: LanguageState) => boolean
  /** Null for a new one. */
  id: string | null
  kind: EntryKind<Item, Written, Shared>
  /** To begin with, if it is one of the others. */
  language: string | null
  listAddress: string
  newBadge?: ReactNode
  newTitle?: string
  /** Answers whether it asks something before what is on the screen is saved. */
  onAsk?: (editing: Editing<Item, Shared>) => boolean
  onClose: () => void
  /** Of a new one. It begins with nothing if it is left out. */
  origin?: Origin<Item>
  removable?: boolean
  /** A card beside the fields. */
  shared: (props: SharedProps<Shared>, item: Item | null) => ReactNode
  /** What people have to know about a language, above the tabs. */
  top?: (locale: string, state: LanguageState) => ReactNode
  /** What a translation begins with while the item is new itself. */
  translate: (written: Written) => Written
}) {
  const { request, text, writtenOf } = kind
  const locale = useLocale()
  const noun = kind.noun[locale]
  const words = editorWords(locale, text.noun)
  const { states } = contentText(locale, text.noun)
  const { text: editText } = useEditText(noun)
  const client = useQueryClient()
  const site = useQuery(siteQuery).data
  const timeZone = site?.timeZone ?? 'Asia/Seoul'
  const codes = useQuery(siteLanguagesQuery).data
  const owner = codes?.[0] ?? site?.defaultLocale ?? 'ko'
  const languages = codes ?? [owner]

  const [item, setItem] = useState<Item | null>(null)
  /** What a new one has in the default language to begin with. */
  const blank = origin ? writtenOf(origin.item) : kind.blank
  const [written, setWritten] = useState(blank)
  /** Nothing until someone has chosen something, for a new one. */
  const [shared, setShared] = useState<Partial<Shared>>({})
  const [translations, setTranslations] = useState<
    Record<string, Translation<Written>>
  >({})
  const [openTab, setOpenTab] = useState<string | null>(null)
  const [version, setVersion] = useState(0)
  const [errors, setErrors] = useState<Errors>({})
  /** Languages with another image than the one that their description was for. */
  const [replaced, setReplaced] = useState<string[]>([])
  const [busy, setBusy] = useState(false)
  const [failure, setFailure] = useState<unknown>(null)
  const [attempt, setAttempt] = useState(0)
  const [menuOpen, setMenuOpen] = useState(false)
  const [deleting, setDeleting] = useState(false)
  const [conflict, setConflict] = useState<{
    items: ContentConflict[]
    language: string
    latest?: Difference[]
    /** What to do once this is saved. */
    after?: (saved: Item) => Promise<boolean>
  } | null>(null)
  const [deletion, setDeletion] = useState<ContentDeletion | null>(null)
  // A second press while the first request is on its way does nothing.
  const sending = useRef(false)
  /** By language, all of them until one is answered. */
  const unsure = useRef<Record<string, Unsure<Written, Shared>[]>>({})
  const numbers = useNumbers()

  const changed = ({ complete, saved, written: mine }: Translation<Written>) =>
    complete !== saved.complete || !same(mine, writtenOf(saved))
  const start = item ? kind.sharedOf(item) : kind.begin
  const values: Shared = { ...start, ...shared }
  const tab = openTab ?? owner
  const translation = tab === owner ? undefined : translations[tab]
  const shown = translation?.written ?? written
  const known = translation
    ? writtenOf(translation.saved)
    : item
      ? writtenOf(item)
      : undefined
  const dirty =
    !same(values, start) ||
    !same(written, item ? writtenOf(item) : blank) ||
    Object.values(translations).some(changed)

  const stateOf: Partial<Record<string, LanguageState>> = Object.fromEntries(
    (item ?? origin?.item)?.languages.map(({ locale: code, state }) => [
      code,
      state,
    ]) ?? [],
  )
  const readOnly = frozen?.(tab, stateOf[tab] ?? 'missing') ?? false
  /** Someone has looked at a translation that is out of date by saving it. */
  const looked = (code: string, { saved }: Translation<Written>) =>
    code === tab && saved.state === 'outdated'
  /** Whether a translation is finished once this is saved. */
  const isFinished = (code: string) => {
    const own = translations[code]
    if (own && !own.complete) return false
    if (own && (changed(own) || looked(code, own))) return true
    const source = item ? writtenOf(item) : blank
    return stateOf[code] === 'complete' && same(written, source)
  }
  const others = languages.slice(1)

  const show = (loaded: Item) => {
    setItem(loaded)
    setWritten(writtenOf(loaded))
    setShared({})
    setReplaced([])
    setVersion((current) => current + 1)
  }
  /** After something that applies at once. What is being written stays on the screen. */
  const settle = (now: Item) => {
    if (!item) return
    const seen = (['contentEdit', 'optionsEdit'] as const).every(
      (part) => now[part].revision === item[part].revision,
    )
    if (seen) setItem(now)
    // Someone else has changed it as well. Saving has to tell, so the edits that the
    // screen began with stay.
    else if (dirty) setItem({ ...item, ...kind.atOnce?.(now) })
    else show(now)
  }
  const take = (code: string, saved: ContentTranslation) =>
    setTranslations((current) => ({
      ...current,
      [code]: { complete: saved.complete, saved, written: writtenOf(saved) },
    }))
  const load = (code: string) =>
    request<ContentTranslation>(`/${item?.id ?? id}/translations/${code}`)

  const loadBoth = useEffectEvent(() =>
    Promise.all([
      request<Item>(`/${id}`),
      // Someone may have removed the language, which is no reason to show nothing.
      language ? load(language).catch(() => null) : null,
    ]),
  )
  const arrive = useEffectEvent(
    ([loaded, translated]: [Item, ContentTranslation | null]) => {
      show(loaded)
      if (language && translated) {
        take(language, translated)
        setOpenTab(language)
      }
    },
  )
  useEffect(() => {
    if (id === null) return
    let cancelled = false
    loadBoth().then(
      (both) => {
        if (!cancelled) arrive(both)
      },
      (cause: unknown) => {
        if (!cancelled) setFailure(cause)
      },
    )
    return () => {
      cancelled = true
    }
  }, [attempt, id, language])

  const clearError = (...names: string[]) =>
    setErrors((current) =>
      Object.fromEntries(
        Object.entries(current).filter(([name]) => !names.includes(name)),
      ),
    )
  const write = (next: Partial<Written>) => {
    if (tab === owner) setWritten((current) => ({ ...current, ...next }))
    else {
      setTranslations((current) => ({
        ...current,
        [tab]: {
          ...current[tab],
          written: { ...current[tab].written, ...next },
        },
      }))
    }
    clearError(...Object.keys(next), ...(kind.clears?.(next) ?? []))
  }

  /** Shows the reasons below their fields and goes to the first one. */
  const refuse = (code: string, found: Errors) => {
    setOpenTab(code)
    setErrors(found)
    showToast(words.check(Object.keys(found).length), 'error')
    const first = kind.order.find((name) => found[name])
    // The tab may have to change first.
    afterRender(() => {
      const place = document.getElementById(
        `${kind.id}-${kind.placeOf?.[first ?? ''] ?? first}`,
      )
      // The buttons of the formats come before the text that they are for.
      const control = place?.matches('input, select')
        ? place
        : (place?.querySelector<HTMLElement>('[contenteditable=true]') ??
          place?.querySelector<HTMLElement>('button, input, select'))
      control?.focus({ preventScroll: true })
      place?.scrollIntoView({ block: 'center' })
    })
  }
  const check = () => {
    const found = kind.wrong(written, values)
    if (Object.keys(found).length > 0) {
      refuse(owner, found)
      return false
    }
    for (const [code, own] of Object.entries(translations)) {
      const wrong = kind.wrongIn(own.written, own.complete)
      if (Object.keys(wrong).length > 0) {
        refuse(code, wrong)
        return false
      }
    }
    // What it told to correct is correct now, and it would cover the dialogs that ask.
    dismissError()
    return true
  }

  /** True if a dialog or the fields explain the failure. */
  const explain = async (
    cause: unknown,
    code: string,
    after?: (saved: Item) => Promise<boolean>,
  ) => {
    if (!(cause instanceof ContentRequestError)) return false
    const { body } = cause
    if (body.code === 'EDIT_CONFLICT' && Array.isArray(body.conflicts)) {
      setConflict({
        items: await withNames(body.conflicts as ContentConflict[]),
        language: code,
        after,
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
    const refusal = await kind.failure?.(String(body.code))
    if (refusal) {
      const { errors: found, shared: instead } = refusal
      if (instead) setShared((current) => ({ ...current, ...instead }))
      if (Object.keys(found).length > 0) refuse(owner, found)
      return true
    }
    if (body.code === 'INCOMPLETE' && Array.isArray(body.missing)) {
      refuse(
        code,
        Object.fromEntries(
          (body.missing as string[]).map(
            (name) => kind.reasons[name] ?? [name, words.failed],
          ),
        ),
      )
      return true
    }
    return false
  }

  /** After the page has changed, for people who cannot see that. */
  const readNotice = () =>
    afterRender(() => {
      const notice = document.getElementById(`${kind.id}-notice`)
      notice?.focus({ preventScroll: true })
      notice?.scrollIntoView({ block: 'center' })
    })

  const expect = (code: string, sent: Unsure<Written, Shared>) => {
    unsure.current[code] = [...(unsure.current[code] ?? []), sent]
  }

  /** They were written with the text that is saved as `now`. */
  const belongTo = (
    now: Item,
    which: (own: Translation<Written>) => boolean = () => true,
  ) =>
    setTranslations((current) =>
      Object.fromEntries(
        Object.entries(current).map(([code, own]) => [
          code,
          which(own)
            ? {
                ...own,
                saved: { ...own.saved, sourceRevision: now.sourceRevision },
              }
            : own,
        ]),
      ),
    )

  /**
   * What to compare with. After a request that failed, that is what the server has of it
   * by now. Otherwise nobody could take back what it saved without telling this page.
   */
  const catchUp = async (before: Item) => {
    const nothing = { content: before, options: before, shared: start }
    const sent = unsure.current[owner]
    if (!sent) return { ...nothing, current: before }
    const current = await request<Item>(`/${before.id}`)
    const now = kind.sharedOf(current)
    const names = Object.keys(now) as (keyof Shared)[]
    const isMine = (name: keyof Shared) =>
      sent.some(
        ({ shared: own }) => own && name in own && same(now[name], own[name]),
      )
    const arrived = names.filter(isMine)
    // One number counts the edits of all of them, also those of someone else.
    const isAllMine =
      sent.some(({ shared: own }) => own && Object.keys(own).length > 0) &&
      names.every((name) => same(now[name], start[name]) || isMine(name))
    const text = writtenOf(current)
    return {
      // Without what it had, someone else may have changed it.
      content: sent.some((one) => one.written && same(text, one.written))
        ? current
        : before,
      current,
      options: isAllMine ? current : before,
      shared: {
        ...start,
        ...Object.fromEntries(arrived.map((name) => [name, now[name]])),
      },
    }
  }

  const save = async (
    seen: ContentConflict[] = [],
    after?: (saved: Item) => Promise<boolean>,
  ) => {
    if (sending.current || !check()) return
    setConflict(null)
    sending.current = true
    setBusy(true)
    // Which language a failure is about.
    let code = owner
    const about = conflict?.language
    const revisionOf = (part: ContentConflict['part'], own: number) =>
      (about === code &&
        seen.find((edit) => edit.part === part)?.edit.revision) ||
      own
    const create = async (): Promise<Item> => {
      expect(owner, { shared: values, written })
      const body = { ...kind.extra, ...values, ...kind.bodyOf(written) }
      const made = await request<Item>('', 'POST', body, numbers.now)
      numbers.next()
      return made
    }
    /** Instead of one that someone has deleted since. */
    const createAnother = () => {
      unsure.current = {}
      numbers.next()
      return create()
    }
    /** What an earlier request has made, as it was before anyone else could change it. */
    const madeBefore = async (id: string) => {
      const now = await request<Item>(`/${id}`)
      const first = {
        ...now,
        contentEdit: { ...now.contentEdit, revision: 0 },
        optionsEdit: { ...now.optionsEdit, revision: 0 },
      }
      // What is being written stays on the screen.
      setItem(first)
      belongTo(first)
      return first
    }
    /** What to do if this page made it, and someone has deleted it since. */
    const ifGone =
      <T,>(then: () => T) =>
      (cause: unknown) => {
        const isGone =
          cause instanceof ContentRequestError &&
          [404, 410].includes(cause.status)
        if (id === null && isGone) return then()
        throw cause
      }
    try {
      let made: Item | undefined
      let before = item
      if (!before) {
        try {
          made = await create()
        } catch (cause) {
          if (!(cause instanceof AlreadyMade)) throw cause
          before = await madeBefore(cause.id).catch(ifGone(() => null))
          if (!before) made = await createAnother()
        }
      }
      const known = before && (await catchUp(before).catch(ifGone(() => null)))
      let current = made ?? known?.current
      const outdated = others.filter(
        (code) => stateOf[code] === 'complete' && !isFinished(code),
      )
      if (!current) current = await createAnother()
      else if (before && known) {
        const chosen = Object.fromEntries(
          Object.entries(values).filter(
            ([name, value]) => !same(value, known.shared[name as keyof Shared]),
          ),
        ) as Partial<Shared>
        const rewritten = !same(written, writtenOf(known.content))
        const changes = { ...chosen, ...(rewritten && kind.bodyOf(written)) }
        if (Object.keys(changes).length > 0) {
          expect(owner, {
            shared: chosen,
            written: rewritten ? written : undefined,
          })
          current = await request<Item>(`/${before.id}`, 'PUT', {
            ...changes,
            base: {
              content: revisionOf(
                'content',
                known.content.contentEdit.revision,
              ),
              options: revisionOf(
                'options',
                known.options.optionsEdit.revision,
              ),
            },
          }).catch(ifGone(createAnother))
        }
      }
      if (!current) return
      delete unsure.current[owner]
      show(current)
      const { id: savedId, sourceRevision } = current
      // The original that this person has just saved is not news to them, unless
      // someone else has saved in between.
      const isOwn = ({ saved }: Translation<Written>) =>
        !before ||
        !known ||
        (saved.sourceRevision === before.sourceRevision &&
          sourceRevision <= known.content.sourceRevision + 1)
      // Also if saving one of them fails.
      belongTo(current, isOwn)

      let changedAgain = false
      for (const [other, opened] of Object.entries(translations)) {
        const address = `/${savedId}/translations/${other}`
        code = other
        const sent = unsure.current[other]
        const now = sent && (await request<ContentTranslation>(address))
        const arrived =
          now &&
          sent.some(
            (one) =>
              now.complete === one.complete &&
              same(writtenOf(now), one.written),
          )
        const mine = arrived ? { ...opened, saved: now } : opened
        if (!changed(mine) && !looked(other, mine)) {
          if (arrived) take(other, now)
          continue
        }
        const { complete, written: text } = mine
        expect(other, { complete, written: text })
        const saved = await request<ContentTranslation>(address, 'PUT', {
          ...kind.bodyOf(text),
          complete,
          revision: revisionOf('content', mine.saved.revision),
          sourceRevision: isOwn(opened)
            ? sourceRevision
            : mine.saved.sourceRevision,
        })
        delete unsure.current[other]
        take(other, saved)
        if (saved.textChangedAt) {
          changedAgain = true
          setOpenTab(other)
        }
      }
      if (changedAgain) {
        show(await request<Item>(`/${current.id}`))
        showToast(words.savedButChanged(nativeName(owner)), 'info')
      } else if (!after) {
        showToast(
          (outdated.length && kind.savedNote?.(outdated)) || words.saved,
        )
        onClose()
      } else if (await after(current)) onClose()
    } catch (thrown) {
      const inPart = thrown instanceof SavedInPart
      if (inPart) {
        // What is being written stays on the screen.
        const made = thrown.item as Item
        setItem(made)
        belongTo(made)
      }
      if (!(await explain(inPart ? thrown.cause : thrown, code, after))) {
        showToast(words.failed, 'error')
      }
    } finally {
      forgetLists(client)
      sending.current = false
      setBusy(false)
    }
  }

  /** Applies at once. What is being written stays on the screen. */
  const apply = async (
    [path, method]: [string, string],
    done: (answer: Item) => string,
    failed: string,
  ) => {
    if (!item || sending.current) return
    sending.current = true
    setBusy(true)
    try {
      const answer = await request<Item>(`/${item.id}${path}`, method)
      showToast(done(answer))
      if (method === 'DELETE') onClose()
      else settle(answer)
    } catch (cause) {
      if (cause instanceof ContentRequestError && cause.status === 409) {
        // Something else holds since the page was opened, or someone was faster.
        const now = await request<Item>(`/${item.id}`).catch(() => null)
        if (now) {
          settle(now)
          readNotice()
        }
      } else if (!(await explain(cause, owner))) showToast(failed, 'error')
    } finally {
      forgetLists(client)
      setDeleting(false)
      sending.current = false
      setBusy(false)
    }
  }

  const compare = async () => {
    if (!conflict || !item) return
    const { items, language: code, after } = conflict
    try {
      const mine = code === owner ? written : translations[code].written
      const latest = code === owner ? await request<Item>(`/${item.id}`) : null
      const other = latest ? null : await load(code)
      const theirs = latest ?? other
      const now = latest ? kind.sharedOf(latest) : values
      const all = kind.differences(
        { shared: values, written: mine },
        { shared: now, written: theirs ? writtenOf(theirs) : kind.blank },
      )
      const edits = items.map(({ part }): ContentConflict => ({
        edit: latest
          ? part === 'options'
            ? latest.optionsEdit
            : latest.contentEdit
          : {
              editedAt: other?.updatedAt ?? null,
              editedBy: other?.updatedBy ?? null,
              revision: other?.revision ?? 0,
            },
        part,
      }))
      setConflict({
        // The comparison names the edits that it shows, not the ones before.
        items: await withNames(edits),
        language: code,
        latest: all.filter(
          (one) =>
            one.latest !== one.mine &&
            items.some(({ part }) => part === one.part),
        ),
        after,
      })
    } catch (cause) {
      setConflict(null)
      if (!(await explain(cause, code))) showToast(words.loadFailed, 'error')
    }
  }

  const open = async (code: string) => {
    setErrors({})
    if (code !== owner && !translations[code]) {
      try {
        if (item) take(code, await load(code))
        else if (origin) take(code, await origin.load(code))
        else {
          const { fields = {}, title = '' } = kind.bodyOf(
            translate(written),
          ) as Partial<ContentTranslation>
          take(code, { ...NOT_WRITTEN, fields, title })
        }
      } catch (cause) {
        if (!(await explain(cause, code))) showToast(words.loadFailed, 'error')
        return
      }
    }
    setOpenTab(code)
  }

  const back = { href: listAddress, label: text.back }
  if (failure instanceof ContentRequestError) {
    if (failure.status === 404 || failure.status === 410) {
      return <ErrorPage kind="missing" />
    }
    if (failure.status === 403) return <ErrorPage kind="forbidden" />
  }
  if (id !== null && !item) {
    return (
      <PageBody back={back} title={text.noun}>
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
                  setAttempt(attempt + 1)
                }}
                variant="secondary"
              >
                {text.retry}
              </Button>
            </ListMessage>
          ) : (
            <Skeleton height="12px" width="320px" />
          )}
        </Box>
      </PageBody>
    )
  }

  const seenEdits = (conflict?.items ?? []).map(({ edit, part }) => {
    const about = languageName(conflict?.language ?? owner, locale)
    const what =
      part === 'options'
        ? text.saved.options
        : { en: `the ${about} content`, ko: `${about} 내용` }[locale]
    return {
      at: edit.editedAt ?? '',
      by: edit.editedBy ?? '',
      changed: {
        en: `${what} of this ${noun}`,
        ko: `이 ${noun}의 ${particle(what, '을', '를')}`,
      }[locale],
      part,
      saved: { en: what, ko: particle(what, '과', '와') }[locale],
    }
  })
  const only = translation ? nativeName(tab) : undefined
  const locked = kind.locked(shown)
  const around = kind.textIn?.(tab) ?? text
  const change =
    translation || readOnly
      ? undefined
      : (next: Partial<Shared>) => {
          setShared((current) => ({ ...current, ...next }))
          clearError(...Object.keys(next), ...(kind.settles?.(next) ?? []))
        }
  const editing: Editing<Item, Shared> = {
    apply,
    busy,
    check,
    dirty,
    explain: (cause) => explain(cause, owner),
    finishing: others.filter(
      (code) => isFinished(code) && stateOf[code] !== 'complete',
    ),
    item,
    readNotice,
    readOnly,
    refuse: (found) => refuse(owner, found),
    save: (after) => void save([], after),
    show,
    unfinished: others.filter((code) => !isFinished(code)),
    values,
  }
  const more = buttons && <Part editing={editing} of={buttons} />

  const saveButton = !readOnly && (
    <Button
      disabled={busy}
      onClick={() => {
        if (onAsk && (!check() || onAsk(editing))) return
        void save()
      }}
    >
      {text.save}
    </Button>
  )
  return (
    <PageBody
      action={
        <>
          <Flex display={['none', 'flex']} flexShrink={0} gap="16px">
            {item && removable && (
              <Button
                disabled={busy}
                icon={
                  <Flex color="$caption">
                    <TrashIcon aria-hidden="true" size={20} />
                  </Flex>
                }
                onClick={() => setDeleting(true)}
                variant="secondary"
              >
                {text.delete}
              </Button>
            )}
            {more}
            {saveButton}
          </Flex>
          {item && removable && (
            <>
              <Box
                display={['block', 'none']}
                selectors={{ '& > button': { px: '13px' } }}
              >
                <Button
                  aria-haspopup="dialog"
                  aria-label={text.more}
                  onClick={() => setMenuOpen(true)}
                  variant="secondary"
                >
                  <DotsThreeVerticalIcon aria-hidden="true" size={20} />
                </Button>
              </Box>
              <ActionSheet
                actions={[
                  {
                    danger: true,
                    disabled: busy,
                    icon: <TrashIcon size={16} />,
                    label: text.delete,
                    onSelect: () => setDeleting(true),
                  },
                ]}
                label={text.more}
                onClose={() => setMenuOpen(false)}
                open={menuOpen}
              />
            </>
          )}
        </>
      }
      back={back}
      badge={item ? badge(item) : newBadge}
      title={item ? kind.nameOf(item) : (newTitle ?? text.new)}
    >
      {dirty && !busy && <LeaveGuard />}
      {top?.(tab, stateOf[tab] ?? 'missing')}
      {languages.length > 1 && (
        <LanguageTabs
          label={words.languages}
          onChange={(code) => void open(code)}
          states={states}
          tabs={languages.map((code) => ({
            locale: code,
            state: stateOf[code] ?? 'missing',
          }))}
          value={tab}
        />
      )}
      {item && known && above?.(item, known)}
      {!readOnly && translation?.saved.textChangedAt && (
        <Alert
          description={around.sourceNote(
            timeAt(translation.saved.textChangedAt, timeZone),
          )}
          title={kind.sourceTitle(nativeName(owner))}
          tone="warning"
        />
      )}
      <Grid
        alignItems="start"
        gap={['16px', '24px']}
        // On tablets the fields would be too narrow for their buttons.
        gridTemplateColumns={[
          'minmax(0, 1fr)',
          null,
          null,
          'minmax(0, 1fr) 400px',
        ]}
      >
        <VStack gap={['16px', '24px']}>
          {renderFields({
            begun: translation?.saved.revision === 0,
            errors,
            language: only,
            onReplaced: (on) =>
              setReplaced((current) => [
                ...current.filter((code) => code !== tab),
                ...(on ? [tab] : []),
              ]),
            owner: nativeName(owner),
            readOnly,
            replaced: replaced.includes(tab),
            saved: known,
            source: translation && written,
            version: `${tab}-${version}`,
            write,
            written: shown,
          })}
        </VStack>
        <VStack gap={['16px', '24px']}>
          {translation && !readOnly && (
            <SideCard title={text.translation.title(nativeName(tab))}>
              <VStack gap="8px">
                <Flex>
                  <LabeledCheckbox
                    checked={translation.complete}
                    disabled={!translation.complete && Boolean(locked)}
                    onChange={(complete) =>
                      setTranslations((current) => ({
                        ...current,
                        [tab]: { ...current[tab], complete },
                      }))
                    }
                  >
                    {text.translation.complete}
                  </LabeledCheckbox>
                </Flex>
                <Text
                  color="$caption"
                  typography="caption"
                  wordBreak="keep-all"
                >
                  {(!translation.complete && locked) || around.translation.help}
                </Text>
              </VStack>
            </SideCard>
          )}
          {renderShared(
            {
              errors,
              onChange: change,
              owner: nativeName(owner),
              readOnly,
              values,
            },
            item,
          )}
          {aside}
        </VStack>
      </Grid>

      <BottomBar>
        {more}
        {saveButton}
      </BottomBar>

      {dialogs && <Part editing={editing} of={dialogs} />}
      {deleting && item && (
        <DeleteEntry
          busy={busy}
          name={kind.nameOf(item)}
          onClose={() => setDeleting(false)}
          onConfirm={() =>
            void apply(['', 'DELETE'], () => text.deleted, text.deleteFailed)
          }
          shown={kind.isShown(item)}
          shownFirst={kind.shownFirst}
          text={text}
        />
      )}
      {conflict && !conflict.latest && (
        <ConflictNotice
          edits={seenEdits}
          onClose={() => setConflict(null)}
          onSave={() => void save(conflict.items, conflict.after)}
          onShow={() => void compare()}
          text={editText}
        />
      )}
      {conflict?.latest && (
        <ConflictCompare
          differences={conflict.latest}
          edits={seenEdits}
          onClose={() => setConflict(null)}
          onSave={() => void save(conflict.items, conflict.after)}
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
