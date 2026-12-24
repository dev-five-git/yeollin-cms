'use client'

import { Box, Flex, Grid, Text, VStack } from '@devup-ui/react'
import { ArrowCounterClockwiseIcon } from '@phosphor-icons/react/dist/ssr/ArrowCounterClockwise'
import { DotsThreeVerticalIcon } from '@phosphor-icons/react/dist/ssr/DotsThreeVertical'
import { TrashIcon } from '@phosphor-icons/react/dist/ssr/Trash'
import { WifiSlashIcon } from '@phosphor-icons/react/dist/ssr/WifiSlash'
import { useQuery, useQueryClient } from '@tanstack/react-query'
import { useEffect, useRef, useState } from 'react'

import { ActionSheet } from '@/components/common/ActionSheet'
import { Alert } from '@/components/common/Alert'
import { Badge } from '@/components/common/Badge'
import { BottomBar } from '@/components/common/BottomBar'
import { Button } from '@/components/common/Button'
import { LabeledCheckbox } from '@/components/common/LabeledCheckbox'
import { LeaveGuard } from '@/components/common/LeaveGuard'
import { Skeleton } from '@/components/common/Skeleton'
import { TextField } from '@/components/common/TextField'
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
import { useAltRequired } from '@/lib/images'
import { useLocale } from '@/lib/locale'
import { siteLanguagesQuery, siteQuery } from '@/lib/site'
import { showToast } from '@/lib/toast'

import {
  type Banner,
  type BannerFields,
  canShowAgain,
  positionsQuery,
  request,
} from './api'
import { DeleteBanner, SaveAndShow, StopBanner } from './BannerDialogs'
import { ImageSlot } from './BannerImages'
import { SHOWING_TONES } from './BannerRows'
import { bannersText } from './banners-text'
import { type Shared, ShowingCard } from './ShowingCard'

type Saved = Omit<ContentTranslation, 'fields'> & { fields: BannerFields }

interface Translation {
  complete: boolean
  fields: BannerFields
  /** As it was loaded or saved last. */
  saved: Saved
}

const BLANK: BannerFields = {
  alt: '',
  image: null,
  link: '',
  mobileImage: null,
  newWindow: false,
}

const sharedOf = (banner: Banner): Shared => ({
  endsOn: banner.endsOn ?? '',
  name: banner.name,
  positionId: banner.positionId,
  startsOn: banner.startsOn,
})
const changed = ({ complete, fields, saved }: Translation) =>
  complete !== saved.complete || !same(fields, saved.fields)
const hasImage = ({ image, mobileImage }: BannerFields) =>
  Boolean(image ?? mobileImage)
/** The rule of the server, to answer before anything is sent. */
const isAddress = (link: string) =>
  /^(https?:|mailto:|tel:)/i.test(link) || /^\/(?![/\\])/.test(link)

/** Writes one banner in every language. Figma: CT-10 (10:31273). */
export function BannerEditor({
  id,
  language,
  listAddress,
  onClose,
  position,
}: {
  /** Null for a new banner. */
  id: string | null
  /** To begin with, if it is one of the others. */
  language: string | null
  listAddress: string
  onClose: () => void
  /** Slug of the position that a new banner begins with. */
  position: string | null
}) {
  const locale = useLocale()
  const text = bannersText(locale)
  const words = editorWords(locale, text.banner)
  const { states } = contentText(locale, text.banner)
  const { text: editText } = useEditText(locale === 'ko' ? '배너' : 'banner')
  const client = useQueryClient()
  const site = useQuery(siteQuery).data
  const timeZone = site?.timeZone ?? 'Asia/Seoul'
  const today = todayAt(timeZone)
  const codes = useQuery(siteLanguagesQuery).data
  const owner = codes?.[0] ?? site?.defaultLocale ?? 'ko'
  const languages = codes ?? [owner]
  const { data: positions = [] } = useQuery(positionsQuery)
  const altRequired = useAltRequired()

  const [banner, setBanner] = useState<Banner | null>(null)
  const [fields, setFields] = useState(BLANK)
  /** Nothing until someone has chosen something, for a new banner. */
  const [shared, setShared] = useState<Partial<Shared>>({})
  const [translations, setTranslations] = useState<Record<string, Translation>>(
    {},
  )
  const [openTab, setOpenTab] = useState<string | null>(null)
  const [errors, setErrors] = useState<Record<string, string>>({})
  /** Languages with another image than the one that their description was for. */
  const [replaced, setReplaced] = useState<string[]>([])
  const [busy, setBusy] = useState(false)
  const [failure, setFailure] = useState<unknown>(null)
  const [attempt, setAttempt] = useState(0)
  const [menuOpen, setMenuOpen] = useState(false)
  const [asking, setAsking] = useState<'delete' | 'show' | 'stop' | null>(null)
  const [conflict, setConflict] = useState<{
    /** Whether to show the banner again once this is saved. */
    andShow: boolean
    items: ContentConflict[]
    language: string
    latest?: Difference[]
  } | null>(null)
  const [deletion, setDeletion] = useState<ContentDeletion | null>(null)
  // A second press while the first request is on its way does nothing.
  const sending = useRef(false)

  const begin: Shared = banner
    ? sharedOf(banner)
    : {
        endsOn: '',
        name: '',
        positionId:
          (positions.find(({ slug }) => slug === position) ?? positions[0])
            ?.id ?? '',
        startsOn: today,
      }
  const values = { ...begin, ...shared }
  const tab = openTab ?? owner
  const translation = tab === owner ? undefined : translations[tab]
  const shown = translation?.fields ?? fields
  const dirty =
    !same(values, begin) ||
    !same(fields, banner?.fields ?? BLANK) ||
    Object.values(translations).some(changed)
  const stopper = useQuery({
    ...accountNameQuery(banner?.stopped?.by ?? ''),
    enabled: Boolean(banner?.stopped),
  }).data

  const show = (loaded: Banner) => {
    setBanner(loaded)
    setFields(loaded.fields)
    setShared({})
    setReplaced([])
  }
  /** After something that applies at once. What is being written stays on the screen. */
  const settle = (now: Banner) => {
    if (!banner) return
    const known = (['contentEdit', 'optionsEdit'] as const).every(
      (part) => now[part].revision === banner[part].revision,
    )
    if (known) setBanner(now)
    // Someone else has changed it as well. Saving has to tell, so the edits that the
    // screen began with stay.
    else if (dirty) {
      setBanner({ ...banner, showing: now.showing, stopped: now.stopped })
    } else show(now)
  }
  const take = (code: string, saved: Saved) =>
    setTranslations((current) => ({
      ...current,
      [code]: { complete: saved.complete, fields: saved.fields, saved },
    }))
  const load = (code: string) =>
    request<Saved>(`/${banner?.id ?? id}/translations/${code}`)

  useEffect(() => {
    if (id === null) return
    let cancelled = false
    Promise.all([
      request<Banner>(`/${id}`),
      // Someone may have removed the language, which is no reason to show nothing.
      language &&
        request<Saved>(`/${id}/translations/${language}`).catch(() => null),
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
  }, [attempt, id, language])

  const clearError = (...names: string[]) =>
    setErrors((current) =>
      Object.fromEntries(
        Object.entries(current).filter(([name]) => !names.includes(name)),
      ),
    )
  const write = (next: Partial<BannerFields>) => {
    if (tab === owner) setFields((current) => ({ ...current, ...next }))
    else {
      setTranslations((current) => ({
        ...current,
        [tab]: {
          ...current[tab],
          fields: { ...current[tab].fields, ...next },
        },
      }))
    }
    clearError(
      ...Object.keys(next),
      ...('mobileImage' in next ? ['image'] : []),
    )
  }

  /** Shows the reasons below their fields and goes to the first one. */
  const refuse = (code: string, found: Record<string, string>) => {
    setOpenTab(code)
    setErrors(found)
    showToast(words.check(Object.keys(found).length), 'error')
    const first = ['image', 'alt', 'link', 'endsOn', 'name'].find(
      (name) => found[name],
    )
    // The tab may have to change first.
    requestAnimationFrame(() =>
      requestAnimationFrame(() => {
        const place = document.getElementById(
          // The first day is in the same field, and it is not what is wrong.
          first === 'endsOn' ? 'banner-lastDay' : `banner-${first}`,
        )
        const control =
          place instanceof HTMLInputElement
            ? place
            : place?.querySelector<HTMLElement>('button, input')
        control?.focus({ preventScroll: true })
        place?.scrollIntoView({ block: 'center' })
      }),
    )
  }
  const wrongIn = (written: BannerFields, needed: boolean) => ({
    ...(needed && !hasImage(written) && { image: text.images.error }),
    ...(needed &&
      altRequired &&
      hasImage(written) &&
      !written.alt.trim() && { alt: text.alt.error }),
    ...(written.link && !isAddress(written.link) && { link: text.link.error }),
  })
  const check = () => {
    const found = {
      ...wrongIn(fields, true),
      ...(values.endsOn &&
        values.endsOn < (values.startsOn || today) && {
          endsOn: text.period.error,
        }),
      ...(!values.name.trim() && { name: text.name.error }),
    }
    if (Object.keys(found).length > 0) {
      refuse(owner, found)
      return false
    }
    for (const [code, item] of Object.entries(translations)) {
      const wrong = wrongIn(item.fields, item.complete)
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
      const reasons: Record<string, [string, string]> = {
        alt: ['alt', text.alt.error],
        image: ['image', text.images.error],
        title: ['name', text.name.error],
      }
      refuse(
        code,
        Object.fromEntries(
          (body.missing as string[]).map(
            (name) => reasons[name] ?? [name, words.failed],
          ),
        ),
      )
      return true
    }
    return false
  }

  /** After the page has changed, for people who cannot see that. */
  const readNotice = () =>
    requestAnimationFrame(() =>
      requestAnimationFrame(() => {
        const notice = document.getElementById('banner-notice')
        notice?.focus({ preventScroll: true })
        notice?.scrollIntoView({ block: 'center' })
      }),
    )

  /** Shows again what has just been saved. True if the site has it. */
  const showSaved = async (saved: Banner) => {
    try {
      const { showing } = await request<Banner>(`/${saved.id}/show`, 'POST')
      showToast(
        text.saveAndShow.done[showing === 'planned' ? 'planned' : 'now'],
      )
      return true
    } catch (cause) {
      if (cause instanceof ContentRequestError && cause.status === 409) {
        // Its last day has ended in the meantime.
        show(await request<Banner>(`/${saved.id}`))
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
    const revisionOf = (part: ContentConflict['part'], known: number) =>
      (about === code &&
        seen.find((item) => item.part === part)?.edit.revision) ||
      known
    try {
      const before = banner
      let current = before
      if (!before) {
        current = await request<Banner>('', 'POST', { ...values, fields })
      } else {
        const chosen = Object.fromEntries(
          Object.entries(shared).filter(
            ([name, value]) => value !== begin[name as keyof Shared],
          ),
        )
        const changes = {
          ...chosen,
          ...(!same(fields, before.fields) && { fields }),
        }
        if (Object.keys(changes).length > 0) {
          current = await request<Banner>(`/${before.id}`, 'PUT', {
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
      for (const [other, item] of Object.entries(translations)) {
        const looked = other === tab && item.saved.state === 'outdated'
        if (!changed(item) && !looked) continue
        code = other
        // The original that this person has just saved is not news to them, unless
        // someone else has saved in between.
        const own =
          !before ||
          (item.saved.sourceRevision === before.sourceRevision &&
            current.sourceRevision <= before.sourceRevision + 1)
        const saved = await request<Saved>(
          `/${current.id}/translations/${other}`,
          'PUT',
          {
            complete: item.complete,
            fields: item.fields,
            revision: revisionOf('content', item.saved.revision),
            sourceRevision: own
              ? current.sourceRevision
              : item.saved.sourceRevision,
          },
        )
        take(other, saved)
        if (saved.textChangedAt) {
          changedAgain = true
          setOpenTab(other)
        }
      }
      if (changedAgain) {
        show(await request<Banner>(`/${current.id}`))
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
    done: (answer: Banner) => string,
    failed: string,
  ) => {
    if (!banner || sending.current) return
    sending.current = true
    setBusy(true)
    try {
      const answer = await request<Banner>(`/${banner.id}${path}`, method)
      showToast(done(answer))
      if (method === 'DELETE') onClose()
      else settle(answer)
    } catch (cause) {
      if (cause instanceof ContentRequestError && cause.status === 409) {
        // Its days are over since the page was opened, or someone was faster.
        const now = await request<Banner>(`/${banner.id}`).catch(() => null)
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
    if (!conflict || !banner) return
    const { andShow, items, language: code } = conflict
    try {
      const mine = code === owner ? fields : translations[code].fields
      const latest =
        code === owner ? await request<Banner>(`/${banner.id}`) : null
      const other = latest ? null : await load(code)
      const theirs = latest?.fields ?? other?.fields ?? BLANK
      const nameOf = (positionId: string) =>
        positions.find((one) => one.id === positionId)?.name ?? ''
      const period = ({ endsOn, startsOn }: Shared) =>
        `${startsOn || today} ~ ${endsOn || text.period.stays}`
      const now = latest ? sharedOf(latest) : values
      const all: Difference[] = [
        ...(['image', 'mobileImage'] as const).map((name) => ({
          image: true,
          label: name === 'image' ? text.images.wide : text.images.mobile,
          latest: theirs[name] ?? '',
          mine: mine[name] ?? '',
          part: 'content',
        })),
        ...(['alt', 'link'] as const).map((name) => ({
          label: text[name].label,
          latest: theirs[name],
          mine: mine[name],
          part: 'content',
        })),
        {
          label: text.link.newWindow,
          latest: theirs.newWindow ? '✓' : '',
          mine: mine.newWindow ? '✓' : '',
          part: 'content',
        },
        {
          label: text.name.label,
          latest: now.name,
          mine: values.name,
          part: 'content',
        },
        {
          label: text.position,
          latest: nameOf(now.positionId),
          mine: nameOf(values.positionId),
          part: 'options',
        },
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
            items.some((item) => item.part === one.part),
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
        take(
          code,
          banner
            ? await load(code)
            : {
                complete: false,
                fields: { ...fields, alt: '' },
                mediaChangedAt: null,
                revision: 0,
                sourceRevision: 0,
                state: 'missing',
                textChangedAt: null,
                title: '',
                updatedAt: null,
                updatedBy: null,
              },
        )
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
  if (id !== null && !banner) {
    return (
      <PageBody back={back} title={text.banner}>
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
  const over = Boolean(banner?.endsOn && banner.endsOn < today)
  const appears =
    banner?.showing !== 'shown' &&
    !banner?.stopped &&
    startsOn <= today &&
    (!endsOn || endsOn >= today)
  const notice = (() => {
    if (!banner) return null
    const { stopped } = banner
    const { notices } = text
    const until = banner.endsOn ?? ''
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
  const stateOf = Object.fromEntries(
    banner?.languages.map((item) => [item.locale, item.state]) ?? [],
  )
  const seenEdits = (conflict?.items ?? []).map(({ edit, part }) => {
    const called =
      part === 'options'
        ? { en: 'the days or the position', ko: '노출 설정' }[locale]
        : { en: 'the content', ko: '내용' }[locale]
    const language = languageName(conflict?.language ?? owner, locale)
    const what = part === 'options' ? called : `${language} ${called}`
    return {
      at: edit.editedAt ?? '',
      by: edit.editedBy ?? '',
      changed:
        locale === 'ko'
          ? `이 배너의 ${what}을`
          : part === 'options'
            ? `${called} of this banner`
            : `the ${language} content of this banner`,
      part,
      saved:
        locale === 'ko'
          ? `${what}과`
          : part === 'options'
            ? called
            : `the ${language} content`,
    }
  })
  const canComplete =
    hasImage(shown) && (!altRequired || Boolean(shown.alt.trim()))
  const only = translation ? nativeName(tab) : ''

  const saveButton = (
    <Button disabled={busy} onClick={() => void save()}>
      {text.save}
    </Button>
  )
  const showingButton =
    banner?.showing === 'shown' ? (
      <Button
        disabled={busy}
        onClick={() => setAsking('stop')}
        variant="secondary"
      >
        {text.stop}
      </Button>
    ) : (
      banner &&
      canShowAgain(banner, today) && (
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
            {banner && (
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
          {banner && (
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
        banner && (
          <Badge tone={SHOWING_TONES[banner.showing]}>
            {text.showing[banner.showing]}
          </Badge>
        )
      }
      title={banner?.name ?? text.new}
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
        <Box id="banner-notice" outline="none" tabIndex={-1}>
          <Alert description={notice[1]} title={notice[0]} tone="info" />
        </Box>
      )}
      {translation?.saved.textChangedAt && (
        <Alert
          description={text.source.note(
            timeAt(translation.saved.textChangedAt, timeZone),
          )}
          title={text.source.title(nativeName(owner))}
          tone="warning"
        />
      )}
      <Grid
        alignItems="start"
        gap={['16px', '24px']}
        // On tablets the buttons of the two images would lie on each other.
        gridTemplateColumns={[
          'minmax(0, 1fr)',
          null,
          null,
          'minmax(0, 1fr) 400px',
        ]}
      >
        <VStack gap={['16px', '24px']}>
          <SideCard
            help={
              translation
                ? text.images.helpIn(nativeName(owner), only)
                : text.images.help
            }
            title={text.images.title}
          >
            <VStack gap="20px">
              <Flex flexDirection={['column', 'row']} gap="16px">
                {(['image', 'mobileImage'] as const).map((name) => (
                  <ImageSlot
                    key={`${tab}-${name}`}
                    error={name === 'image' ? errors.image : undefined}
                    id={`banner-${name}`}
                    image={shown[name]}
                    label={
                      name === 'image' ? text.images.wide : text.images.mobile
                    }
                    missing={
                      !hasImage(shown)
                        ? text.images.missing
                        : name === 'image'
                          ? text.images.wideMissing
                          : text.images.mobileMissing
                    }
                    onChange={(image, alt) => {
                      const written = shown.alt.trim()
                      const before =
                        shown[name] ??
                        (translation?.saved ?? banner)?.fields[name]
                      const other = image && before && image !== before
                      if (other && written && alt !== written) {
                        setReplaced((current) => [...current, tab])
                      }
                      write({
                        [name]: image,
                        // What someone has written stays.
                        ...(!written && alt && { alt }),
                      })
                    }}
                    suggestAlt={!translation}
                    text={text}
                  />
                ))}
              </Flex>
              <TextField
                error={errors.alt}
                help={translation ? text.alt.helpIn(only) : text.alt.help}
                id="banner-alt"
                label={text.alt.label}
                maxLength={240}
                onChange={(event) => {
                  setReplaced((current) => current.filter((one) => one !== tab))
                  write({ alt: event.target.value })
                }}
                placeholder={text.alt.placeholder}
                value={shown.alt}
                warning={
                  shown.alt.trim()
                    ? replaced.includes(tab)
                      ? text.alt.replaced
                      : undefined
                    : altRequired || !hasImage(shown)
                      ? undefined
                      : text.alt.warning
                }
              />
            </VStack>
          </SideCard>
          <SideCard title={text.link.title}>
            <TextField
              autoCapitalize="none"
              autoComplete="off"
              error={errors.link}
              id="banner-link"
              inputMode="url"
              label={text.link.label}
              maxLength={2000}
              onChange={(event) => write({ link: event.target.value.trim() })}
              placeholder={text.link.placeholder}
              spellCheck={false}
              value={shown.link}
            />
            <Flex>
              <LabeledCheckbox
                checked={shown.newWindow}
                onChange={(newWindow) => write({ newWindow })}
              >
                {text.link.newWindow}
              </LabeledCheckbox>
            </Flex>
          </SideCard>
        </VStack>
        <VStack gap={['16px', '24px']}>
          {translation && (
            <SideCard title={text.translation.title(only)}>
              <VStack gap="8px">
                <Flex>
                  <LabeledCheckbox
                    checked={translation.complete}
                    disabled={!translation.complete && !canComplete}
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
                  {translation.complete || canComplete
                    ? text.translation.help
                    : hasImage(shown)
                      ? text.translation.locked
                      : text.translation.lockedImage}
                </Text>
              </VStack>
            </SideCard>
          )}
          <ShowingCard
            appears={appears}
            errors={errors}
            onChange={
              translation
                ? undefined
                : (next) => {
                    setShared((current) => ({ ...current, ...next }))
                    clearError(
                      ...Object.keys(next),
                      ...('startsOn' in next ? ['endsOn'] : []),
                    )
                  }
            }
            owner={nativeName(owner)}
            positions={positions}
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
        <StopBanner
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
          planned={values.startsOn > today}
          text={text}
        />
      )}
      {asking === 'delete' && banner && (
        <DeleteBanner
          busy={busy}
          name={banner.name}
          onClose={() => setAsking(null)}
          onConfirm={() =>
            void apply(['', 'DELETE'], () => text.deleted, text.deleteFailed)
          }
          shown={banner.showing === 'shown'}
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
