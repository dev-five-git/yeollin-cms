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
import { Badge } from '@/components/common/Badge'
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
import { contentText } from '@/components/content/list-words'
import { SideCard } from '@/components/content/SideCard'
import { ErrorPage } from '@/components/error/ErrorPage'
import { PageBody } from '@/components/layout/PageBody'
import { ListMessage } from '@/components/list/ListMessage'
import {
  ContentRequestError,
  type ContentTranslation,
  forgetLists,
} from '@/lib/content'
import { same } from '@/lib/content-draft'
import {
  accountName,
  accountNameQuery,
  type ContentConflict,
  type ContentDeletion,
  languageName,
  nativeName,
  withNames,
} from '@/lib/content-edit'
import { timeAt, todayAt } from '@/lib/days'
import { useLocale } from '@/lib/locale'
import { siteLanguagesQuery, siteQuery } from '@/lib/site'
import { showToast } from '@/lib/toast'

import { DeleteShown } from './DeleteShown'
import { SaveAndShow } from './SaveAndShow'
import { ShowingCard } from './ShowingCard'
import {
  canShowAgain,
  type Days,
  SHOWING_TONES,
  type ShownItem,
  type ShownRequest,
} from './shown'
import type { ShownText } from './shown-text'
import { StopShowing } from './StopShowing'

type Errors = Record<string, string>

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

/** What every language shares, in the card with the days. */
export interface SharedProps<Shared> {
  errors: Errors
  /** Left out in the tabs of the other languages, which only show it. */
  onChange?: (next: Partial<Shared>) => void
  values: Shared
}

/** A kind of thing that a site shows for some days. */
export interface ShownKind<
  Item extends ShownItem,
  Written extends object,
  Shared extends Days,
> {
  /** What a new one has to begin with, besides its days. */
  begin: Omit<Shared, keyof Days>
  blank: Written
  /** What the server calls `Written`. */
  bodyOf: (written: Written) => object
  /** Other errors that a change settles. */
  clears?: (next: Partial<Written>) => string[]
  /** Everything that two people can have different, but the days. */
  differences: (
    mine: { shared: Shared; written: Written },
    latest: { shared: Shared; written: Written },
  ) => Difference[]
  /** Begins the IDs of the fields. */
  id: string
  /** Why nobody can declare the translation complete yet. */
  locked: (written: Written) => string | undefined
  nameOf: (item: Item) => string
  noun: Record<'en' | 'ko', string>
  /** Names of the fields, in the order in which they are on the page. */
  order: string[]
  /** Fields and messages, by what the server misses. */
  reasons: Record<string, readonly [string, string]>
  request: ShownRequest
  sharedOf: (item: Item) => Shared
  /** That the default language has changed since the translation. */
  sourceTitle: (owner: string) => string
  text: ShownText
  /** Something that people have to know about what is saved. */
  warning?: (
    saved: Written,
    item: Item,
  ) => { description: string; title: string } | undefined
  writtenOf: (item: ContentTranslation | Item) => Written
  wrongIn: (written: Written, needed: boolean) => Errors
  wrongShared?: (shared: Shared) => Errors
}

interface Translation<Written> {
  complete: boolean
  /** As it was loaded or saved last. */
  saved: ContentTranslation
  written: Written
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

/** Goes there once the page shows what has changed. */
const afterRender = (go: () => void) =>
  requestAnimationFrame(() => requestAnimationFrame(go))

/** Writes one of them in every language. Figma: CT-10 (10:31273), CT-12 (10:32432). */
export function ShownEditor<
  Item extends ShownItem,
  Written extends object,
  Shared extends Days,
>({
  afterDays,
  beforeDays,
  fields: renderFields,
  id,
  kind,
  language,
  listAddress,
  onClose,
  translate,
}: {
  /** In the card with the days, below them. */
  afterDays?: (props: SharedProps<Shared>) => ReactNode
  /** The same above them. */
  beforeDays?: (props: SharedProps<Shared>) => ReactNode
  fields: (props: FieldsProps<Written>) => ReactNode
  /** Null for a new one. */
  id: string | null
  kind: ShownKind<Item, Written, Shared>
  /** To begin with, if it is one of the others. */
  language: string | null
  listAddress: string
  onClose: () => void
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
  const today = todayAt(timeZone)
  const codes = useQuery(siteLanguagesQuery).data
  const owner = codes?.[0] ?? site?.defaultLocale ?? 'ko'
  const languages = codes ?? [owner]

  const [item, setItem] = useState<Item | null>(null)
  const [written, setWritten] = useState(kind.blank)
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
  const [asking, setAsking] = useState<'delete' | 'show' | 'stop' | null>(null)
  const [conflict, setConflict] = useState<{
    /** Whether to show it again once this is saved. */
    andShow: boolean
    items: ContentConflict[]
    language: string
    latest?: Difference[]
  } | null>(null)
  const [deletion, setDeletion] = useState<ContentDeletion | null>(null)
  // A second press while the first request is on its way does nothing.
  const sending = useRef(false)

  const changed = ({ complete, saved, written: mine }: Translation<Written>) =>
    complete !== saved.complete || !same(mine, writtenOf(saved))
  const start = item
    ? kind.sharedOf(item)
    : ({ ...kind.begin, endsOn: '', startsOn: today } as Shared)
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
    !same(written, item ? writtenOf(item) : kind.blank) ||
    Object.values(translations).some(changed)
  const stopper = useQuery({
    ...accountNameQuery(item?.stopped?.by ?? ''),
    enabled: Boolean(item?.stopped),
  }).data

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
    else if (dirty) {
      setItem({ ...item, showing: now.showing, stopped: now.stopped })
    } else show(now)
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
        // The first day is in the same field, and it is not what is wrong.
        `${kind.id}-${first === 'endsOn' ? 'lastDay' : first}`,
      )
      const control =
        place instanceof HTMLInputElement
          ? place
          : place?.querySelector<HTMLElement>(
              'button, input, [contenteditable=true]',
            )
      control?.focus({ preventScroll: true })
      place?.scrollIntoView({ block: 'center' })
    })
  }
  const check = () => {
    const found = {
      ...kind.wrongIn(written, true),
      ...(values.endsOn &&
        values.endsOn < (values.startsOn || today) && {
          endsOn: text.period.error,
        }),
      ...kind.wrongShared?.(values),
    }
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
    return true
  }

  /** True if a dialog or the fields explain the failure. */
  const explain = async (cause: unknown, code: string, andShow = false) => {
    if (!(cause instanceof ContentRequestError)) return false
    const { body } = cause
    if (body.code === 'EDIT_CONFLICT' && Array.isArray(body.conflicts)) {
      setConflict({
        andShow,
        items: await withNames(body.conflicts as ContentConflict[]),
        language: code,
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
    if (body.code === 'END_TOO_EARLY') {
      refuse(owner, { endsOn: text.period.error })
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

  /** Shows again what has just been saved. True if the site has it. */
  const showSaved = async (saved: Item) => {
    try {
      const { showing } = await request<Item>(`/${saved.id}/show`, 'POST')
      showToast(
        text.saveAndShow.done[showing === 'planned' ? 'planned' : 'now'],
      )
      return true
    } catch (cause) {
      if (cause instanceof ContentRequestError && cause.status === 409) {
        // Its last day has ended in the meantime.
        show(await request<Item>(`/${saved.id}`))
        readNotice()
      } else if (!(await explain(cause, owner))) {
        showToast(text.showAgainFailed, 'error')
      }
      return false
    }
  }

  const save = async (seen: ContentConflict[] = [], andShow = false) => {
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
    try {
      const before = item
      let current = before
      if (!before) {
        current = await request<Item>('', 'POST', {
          ...values,
          ...kind.bodyOf(written),
        })
      } else {
        const chosen = Object.fromEntries(
          Object.entries(shared).filter(
            ([name, value]) => value !== start[name as keyof Shared],
          ),
        )
        const changes = {
          ...chosen,
          ...(!same(written, writtenOf(before)) && kind.bodyOf(written)),
        }
        if (Object.keys(changes).length > 0) {
          current = await request<Item>(`/${before.id}`, 'PUT', {
            ...changes,
            base: {
              content: revisionOf('content', before.contentEdit.revision),
              options: revisionOf('options', before.optionsEdit.revision),
            },
          })
        }
      }
      if (!current) return
      show(current)

      let changedAgain = false
      for (const [other, mine] of Object.entries(translations)) {
        const looked = other === tab && mine.saved.state === 'outdated'
        if (!changed(mine) && !looked) continue
        code = other
        // The original that this person has just saved is not news to them, unless
        // someone else has saved in between.
        const own =
          !before ||
          (mine.saved.sourceRevision === before.sourceRevision &&
            current.sourceRevision <= before.sourceRevision + 1)
        const saved = await request<ContentTranslation>(
          `/${current.id}/translations/${other}`,
          'PUT',
          {
            ...kind.bodyOf(mine.written),
            complete: mine.complete,
            revision: revisionOf('content', mine.saved.revision),
            sourceRevision: own
              ? current.sourceRevision
              : mine.saved.sourceRevision,
          },
        )
        take(other, saved)
        if (saved.textChangedAt) {
          changedAgain = true
          setOpenTab(other)
        }
      }
      if (changedAgain) {
        show(await request<Item>(`/${current.id}`))
        showToast(words.savedButChanged(nativeName(owner)), 'info')
      } else if (!andShow) {
        showToast(words.saved)
        onClose()
      } else if (await showSaved(current)) onClose()
    } catch (cause) {
      if (!(await explain(cause, code, andShow))) {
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
        // Its days are over since the page was opened, or someone was faster.
        const now = await request<Item>(`/${item.id}`).catch(() => null)
        if (now) {
          settle(now)
          readNotice()
        }
      } else if (!(await explain(cause, owner))) showToast(failed, 'error')
    } finally {
      forgetLists(client)
      setAsking(null)
      sending.current = false
      setBusy(false)
    }
  }

  /**
   * The site gets what was saved last, and that may not be what is on the screen. So
   * whoever has changed something saves it with the same press.
   */
  const showAgain = () => {
    if (!dirty) {
      return void apply(
        ['/show', 'POST'],
        ({ showing }) =>
          text.shownAgain[showing === 'planned' ? 'planned' : 'now'],
        text.showAgainFailed,
      )
    }
    if (values.endsOn && values.endsOn < today) {
      refuse(owner, { endsOn: text.period.past })
    } else if (check()) setAsking('show')
  }

  const compare = async () => {
    if (!conflict || !item) return
    const { andShow, items, language: code } = conflict
    try {
      const mine = code === owner ? written : translations[code].written
      const latest = code === owner ? await request<Item>(`/${item.id}`) : null
      const other = latest ? null : await load(code)
      const theirs = latest ?? other
      const now = latest ? kind.sharedOf(latest) : values
      const period = ({ endsOn, startsOn }: Days) =>
        `${startsOn || today} ~ ${endsOn || text.period.stays}`
      const all: Difference[] = [
        ...kind.differences(
          { shared: values, written: mine },
          { shared: now, written: theirs ? writtenOf(theirs) : kind.blank },
        ),
        {
          label: text.period.label,
          latest: period(now),
          mine: period(values),
          part: 'options',
        },
      ]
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
        andShow,
        // The comparison names the edits that it shows, not the ones before.
        items: await withNames(edits),
        language: code,
        latest: all.filter(
          (one) =>
            one.latest !== one.mine &&
            items.some(({ part }) => part === one.part),
        ),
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

  const { endsOn, startsOn } = values
  const over = Boolean(item?.endsOn && item.endsOn < today)
  const appears =
    item?.showing !== 'shown' &&
    !item?.stopped &&
    startsOn <= today &&
    (!endsOn || endsOn >= today)
  const notice = (() => {
    if (!item) return null
    const { stopped } = item
    const { notices } = text
    const until = item.endsOn ?? ''
    if (stopped) {
      const when = [timeAt(stopped.at, timeZone), stopper ?? ''] as const
      if (over && !stopped.restored) {
        return [notices.stoppedOver(until), notices.stoppedOverNote]
      }
      return [
        stopped.restored ? notices.restored(...when) : notices.stopped(...when),
        over ? notices.stoppedOverNote : notices.stoppedNote,
      ]
    }
    return over ? [notices.over(until), notices.overNote] : null
  })()
  const warning = item && known && kind.warning?.(known, item)
  const stateOf = Object.fromEntries(
    item?.languages.map(({ locale: code, state }) => [code, state]) ?? [],
  )
  const seenEdits = (conflict?.items ?? []).map(({ edit, part }) => {
    const about = languageName(conflict?.language ?? owner, locale)
    const what =
      part === 'options'
        ? text.saved.options
        : { en: `the ${about} content`, ko: `${about} 내용` }[locale]
    return {
      at: edit.editedAt ?? '',
      by: edit.editedBy ?? '',
      changed: { en: `${what} of this ${noun}`, ko: `이 ${noun}의 ${what}을` }[
        locale
      ],
      part,
      saved: { en: what, ko: `${what}과` }[locale],
    }
  })
  const only = translation ? nativeName(tab) : undefined
  const locked = kind.locked(shown)
  const change = translation
    ? undefined
    : (next: Partial<Shared>) => {
        setShared((current) => ({ ...current, ...next }))
        clearError(
          ...Object.keys(next),
          ...('startsOn' in next ? ['endsOn'] : []),
        )
      }
  const sharedProps = { errors, onChange: change, values }

  const saveButton = (
    <Button disabled={busy} onClick={() => void save()}>
      {text.save}
    </Button>
  )
  const showingButton =
    item?.showing === 'shown' ? (
      <Button
        disabled={busy}
        onClick={() => setAsking('stop')}
        variant="secondary"
      >
        {text.stop}
      </Button>
    ) : (
      item &&
      canShowAgain(item, today) && (
        <Button disabled={busy} onClick={showAgain} variant="secondary">
          {text.showAgain}
        </Button>
      )
    )

  return (
    <PageBody
      action={
        <>
          <Flex display={['none', 'flex']} flexShrink={0} gap="16px">
            {item && (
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
                {text.delete}
              </Button>
            )}
            {showingButton}
            {saveButton}
          </Flex>
          {item && (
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
                    onSelect: () => setAsking('delete'),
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
      badge={
        item && (
          <Badge tone={SHOWING_TONES[item.showing]}>
            {text.showing[item.showing]}
          </Badge>
        )
      }
      title={item ? kind.nameOf(item) : text.new}
    >
      {dirty && !busy && <LeaveGuard />}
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
      {notice && (
        <Box id={`${kind.id}-notice`} outline="none" tabIndex={-1}>
          <Alert description={notice[1]} title={notice[0]} tone="info" />
        </Box>
      )}
      {warning && <Alert {...warning} tone="warning" />}
      {translation?.saved.textChangedAt && (
        <Alert
          description={text.sourceNote(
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
            replaced: replaced.includes(tab),
            saved: known,
            source: translation && written,
            version: `${tab}-${version}`,
            write,
            written: shown,
          })}
        </VStack>
        <VStack gap={['16px', '24px']}>
          {translation && (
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
                  {(!translation.complete && locked) || text.translation.help}
                </Text>
              </VStack>
            </SideCard>
          )}
          <ShowingCard
            after={afterDays?.(sharedProps)}
            appears={appears}
            before={beforeDays?.(sharedProps)}
            error={errors.endsOn}
            id={kind.id}
            onChange={change as ((next: Partial<Days>) => void) | undefined}
            owner={nativeName(owner)}
            text={text}
            values={values}
          />
        </VStack>
      </Grid>

      <BottomBar>
        {showingButton}
        {saveButton}
      </BottomBar>

      {asking === 'stop' && (
        <StopShowing
          busy={busy}
          onClose={() => setAsking(null)}
          onConfirm={() =>
            void apply(['/stop', 'POST'], () => text.stopped, text.stopFailed)
          }
          text={text}
        />
      )}
      {asking === 'show' && (
        <SaveAndShow
          onClose={() => setAsking(null)}
          onConfirm={() => {
            setAsking(null)
            void save([], true)
          }}
          planned={startsOn > today}
          text={text}
        />
      )}
      {asking === 'delete' && item && (
        <DeleteShown
          busy={busy}
          name={kind.nameOf(item)}
          onClose={() => setAsking(null)}
          onConfirm={() =>
            void apply(['', 'DELETE'], () => text.deleted, text.deleteFailed)
          }
          shown={item.showing === 'shown'}
          text={text}
        />
      )}
      {conflict && !conflict.latest && (
        <ConflictNotice
          edits={seenEdits}
          onClose={() => setConflict(null)}
          onSave={() => void save(conflict.items, conflict.andShow)}
          onShow={() => void compare()}
          text={editText}
        />
      )}
      {conflict?.latest && (
        <ConflictCompare
          differences={conflict.latest}
          edits={seenEdits}
          onClose={() => setConflict(null)}
          onSave={() => void save(conflict.items, conflict.andShow)}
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
