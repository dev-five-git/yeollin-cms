'use client'

import { Box, Flex, Text, VStack } from '@devup-ui/react'
import { ArrowCounterClockwiseIcon } from '@phosphor-icons/react/dist/ssr/ArrowCounterClockwise'
import { PlusIcon } from '@phosphor-icons/react/dist/ssr/Plus'
import { TrashIcon } from '@phosphor-icons/react/dist/ssr/Trash'
import { WifiSlashIcon } from '@phosphor-icons/react/dist/ssr/WifiSlash'
import { XIcon } from '@phosphor-icons/react/dist/ssr/X'
import { useQuery, useQueryClient } from '@tanstack/react-query'
import { type ReactNode, useRef, useState } from 'react'
import { flushSync } from 'react-dom'

import { Alert } from '@/components/common/Alert'
import { BottomBar } from '@/components/common/BottomBar'
import { Button } from '@/components/common/Button'
import { Card } from '@/components/common/Card'
import { FieldError } from '@/components/common/Field'
import { FormRow, rowHelp } from '@/components/common/FormRow'
import { IconButton } from '@/components/common/IconButton'
import { InfoTable } from '@/components/common/InfoTable'
import { LabeledCheckbox } from '@/components/common/LabeledCheckbox'
import { LeaveGuard } from '@/components/common/LeaveGuard'
import { Question } from '@/components/common/Question'
import { Skeleton } from '@/components/common/Skeleton'
import { Switch } from '@/components/common/Switch'
import { TextField, TextInput } from '@/components/common/TextField'
import { LanguageTabs } from '@/components/content/LanguageTabs'
import { NamesDialog } from '@/components/content/NamesDialog'
import { SideCard } from '@/components/content/SideCard'
import { PageBody } from '@/components/layout/PageBody'
import { ListMessage } from '@/components/list/ListMessage'
import { pluginText } from '@/components/settings/plugin-text'
import { forgetLists } from '@/lib/content'
import { nativeName } from '@/lib/content-edit'
import { useLocale } from '@/lib/locale'
import { changedFields, useMakeOnce } from '@/lib/make-once'
import { nameOf, type Names } from '@/lib/names'
import { siteLanguagesQuery, siteQuery } from '@/lib/site'
import { dismissError, showToast } from '@/lib/toast'

import {
  type Board,
  BoardError,
  boardsQuery,
  changeBoard,
  createBoard,
  deleteBoard,
  isAlone,
} from './api'
import {
  type BoardDraft,
  type CategoryDraft,
  changesOf,
  draftOf,
  isMegabytes,
  isSlug,
  MOST_MEGABYTES,
  type SwitchName,
  withKeysOf,
} from './board-draft'
import { boardsText } from './boards-text'
import { CategoryRows, focusCategory } from './CategoryRows'
import { DeleteBoard } from './DeleteBoard'

interface BoardEditorProps {
  /** Null for a new board. */
  id: string | null
  listAddress: string
  onClose: () => void
}

/** Settings of one board. Figma: CT-02 (10:27402). */
export function BoardEditor(props: BoardEditorProps) {
  const { id, listAddress } = props
  const text = boardsText(useLocale())
  const boards = useQuery(boardsQuery)
  const languages = useQuery(siteLanguagesQuery)
  const site = useQuery(siteQuery)
  const failed = [boards, languages, site].some(
    ({ data, error }) => error && !data,
  )
  const board = boards.data?.find((one) => one.id === id)
  // The menu may still have the one from before the last post.
  const known = boards.isFetchedAfterMount ? boards.data : undefined

  if (known && languages.data && site.data && (board || !id)) {
    return (
      <Editor
        {...props}
        board={board}
        boards={known}
        languages={languages.data}
        timeZone={site.data.timeZone}
      />
    )
  }
  return (
    <PageBody
      back={{ href: listAddress, label: text.back }}
      narrow
      title={text.title}
    >
      {failed || known ? (
        <Card>
          <ListMessage
            failed
            icon={<WifiSlashIcon size={24} />}
            title={failed ? text.failed : text.gone}
          >
            {failed && (
              <Button
                icon={
                  <ArrowCounterClockwiseIcon aria-hidden="true" size={20} />
                }
                onClick={() => {
                  void boards.refetch()
                  void languages.refetch()
                  void site.refetch()
                }}
                variant="secondary"
              >
                {text.retry}
              </Button>
            )}
          </ListMessage>
        </Card>
      ) : (
        <Skeleton height="240px" width="100%" />
      )}
    </PageBody>
  )
}

type Errors = Partial<Record<'megabytes' | 'name' | 'slug', string>>
/** What to ask before saving, in this order. */
type Doubt = 'approval' | 'hide' | 'slug'

const ADD_CATEGORY = 'add-category'
const FIELDS = {
  megabytes: 'board-megabytes',
  name: 'board-name',
  slug: 'board-slug',
}

function Editor({
  board: loaded,
  boards,
  languages,
  listAddress,
  onClose,
  timeZone,
}: BoardEditorProps & {
  board?: Board
  boards: Board[]
  /** The default one first. */
  languages: string[]
  timeZone: string
}) {
  const locale = useLocale()
  const text = boardsText(locale)
  const words = pluginText(locale)
  const client = useQueryClient()
  const [owner] = languages
  // As it was when the page was opened. Only what is different from it is saved.
  const [board] = useState(loaded)
  const [draft, setDraft] = useState(() => draftOf(board))
  const [language, setLanguage] = useState(owner)
  const [errors, setErrors] = useState<Errors>({})
  const [doubts, setDoubts] = useState<Doubt[]>([])
  const [remember, setRemember] = useState(true)
  const [alone, setAlone] = useState(false)
  const [deleting, setDeleting] = useState(false)
  /** A category to change, or a new one. */
  const [category, setCategory] = useState<CategoryDraft | 'new' | null>(null)
  const [removing, setRemoving] = useState<CategoryDraft | null>(null)
  const [saving, setSaving] = useState(false)
  const sending = useRef(false)
  const once = useMakeOnce<BoardDraft>(boardsQuery.queryKey)
  const added = useRef(0)

  // Others go on to write posts in the meantime.
  const { publishedPosts = 0, reviewPosts = 0 } = loaded ?? {}
  const changes = changesOf(draft, board)
  const changed =
    JSON.stringify(changes) !== JSON.stringify(changesOf(draftOf(board), board))
  const name = board && nameOf(board.names, locale, owner)

  const change = (next: Partial<BoardDraft>) =>
    setDraft((current) => ({ ...current, ...next }))
  const clearError = (field: keyof Errors) =>
    setErrors((current) => ({ ...current, [field]: undefined }))

  const refuse = (found: Errors) => {
    const [first] = Object.keys(found) as (keyof Errors)[]
    flushSync(() => {
      setErrors(found)
      if (first === 'name') setLanguage(owner)
    })
    document.getElementById(FIELDS[first])?.focus()
    showToast(words.check(Object.keys(found).length), 'error')
  }

  const mistakes = () => {
    const found: Errors = {}
    if (!draft.names[owner]?.trim()) found.name = text.name.missing
    if (!draft.slug) found.slug = text.address.missing
    else if (!isSlug(draft.slug)) found.slug = text.address.wrong
    if (draft.attachmentsEnabled && !isMegabytes(draft.attachmentMaxMb)) {
      found.megabytes = text.writing.wrongMegabytes(MOST_MEGABYTES)
    }
    return found
  }

  const reload = () => {
    // Posts have another status without approval, and go with their board.
    forgetLists(client)
    return client.invalidateQueries({
      queryKey: boardsQuery.queryKey,
      refetchType: 'all',
    })
  }

  /** The server has it already, but only its answer got lost. */
  const goOnWith = async (id: string, since: Partial<BoardDraft>) => {
    const all = await client.fetchQuery(boardsQuery)
    const made = all.find((one) => one.id === id)
    if (!made) throw new BoardError(404)
    const wanted = { ...draftOf(made), ...since }
    return changeBoard(id, changesOf(withKeysOf(wanted, made), made))
  }

  const send = async () => {
    if (sending.current) return
    sending.current = true
    setSaving(true)
    setDoubts([])
    try {
      if (!board) {
        await once.make(draft, {
          changed: changedFields,
          create: (_, number) => createBoard(changes, number),
          goOn: goOnWith,
        })
      } else if (changed) {
        await changeBoard(board.id, {
          ...changes,
          ...(changes.slug &&
            publishedPosts > 0 && { rememberOldSlug: remember }),
        })
      }
      await reload()
      showToast(board ? text.saved : text.added)
      onClose()
    } catch (cause) {
      const {
        code = '',
        status = 0,
        usedBy = '',
      } = cause instanceof BoardError ? cause : {}
      if (code === 'DUPLICATE_SLUG') {
        const other = boards.find(({ slug }) => slug === draft.slug)
        refuse({
          slug: text.address.taken(
            other ? nameOf(other.names, locale, owner) : `/${draft.slug}`,
          ),
        })
      } else if (code === 'OLD_SLUG') {
        refuse({ slug: text.address.deleted(usedBy) })
      } else {
        showToast(status === 404 ? text.gone : text.saveFailed, 'error')
      }
      sending.current = false
      setSaving(false)
    }
  }

  const save = () => {
    if (sending.current) return
    const found = mistakes()
    if (Object.keys(found).length > 0) return refuse(found)
    setErrors({})
    dismissError()
    const open: Doubt[] = []
    if (board && changes.slug && publishedPosts > 0) open.push('slug')
    if (board?.approvalEnabled && !draft.approvalEnabled && reviewPosts > 0) {
      open.push('approval')
    }
    if (board?.public && !draft.public && publishedPosts > 0) open.push('hide')
    if (open.length > 0) setDoubts(open)
    else void send()
  }
  /** One question less, or everything is clear. */
  const sure = () => {
    if (doubts.length > 1) setDoubts(doubts.slice(1))
    else void send()
  }

  const turnApproval = async (approvalEnabled: boolean) => {
    change({ approvalEnabled })
    if (!approvalEnabled || board?.approvalEnabled || !(await isAlone())) return
    change({ approvalEnabled: false })
    setAlone(true)
  }

  const saveCategory = (names: Names) => {
    if (category === 'new') {
      added.current += 1
      const key = `new-${added.current}`
      change({ categories: [...draft.categories, { key, names, posts: 0 }] })
    } else if (category) {
      change({
        categories: draft.categories.map((one) =>
          one.key === category.key ? { ...one, names } : one,
        ),
      })
    }
    setCategory(null)
  }
  const removeCategory = ({ key }: CategoryDraft) => {
    const index = draft.categories.findIndex((one) => one.key === key)
    change({ categories: draft.categories.toSpliced(index, 1) })
    focusCategory(index, ADD_CATEGORY)
  }
  const moveCategory = (index: number, by: -1 | 1) =>
    change({
      categories: draft.categories
        .toSpliced(index, 1)
        .toSpliced(index + by, 0, draft.categories[index]),
    })

  const remove = async () => {
    if (!board || sending.current) return
    sending.current = true
    setSaving(true)
    try {
      await deleteBoard(board.id).catch((cause: unknown) => {
        // Someone else was faster.
        if (!(cause instanceof BoardError && cause.status === 404)) throw cause
      })
      await reload()
      showToast(text.deleted)
      onClose()
    } catch {
      showToast(text.deleteFailed, 'error')
      sending.current = false
      setSaving(false)
      setDeleting(false)
    }
  }

  const row = (
    id: SwitchName,
    label: string,
    {
      children,
      help,
      off = text.off,
      on = text.on,
      onChange = (value) => change({ [id]: value }),
      top,
    }: {
      children?: ReactNode
      help?: string
      off?: string
      on?: string
      onChange?: (value: boolean) => void
      top?: boolean
    } = {},
  ) => (
    <FormRow group="switch" help={help} id={id} label={label} tight top={top}>
      <Flex alignItems="center" flexWrap="wrap" gap="12px" minH="24px">
        <Switch
          checked={draft[id]}
          label={label}
          onChange={onChange}
          words={{ off, on }}
        />
        {id === 'attachmentsEnabled' && children}
      </Flex>
      {id !== 'attachmentsEnabled' && children}
    </FormRow>
  )

  const day = new Intl.DateTimeFormat('sv-SE', { dateStyle: 'short', timeZone })
  const oldSlugs =
    board?.oldSlugs.filter(
      ({ slug }) => !draft.removedOldSlugs.includes(slug),
    ) ?? []
  const saveButton = (
    <Button aria-busy={saving} disabled={saving} onClick={save}>
      {board ? text.save : text.create}
    </Button>
  )
  const deleteButton = board && (
    <Button
      disabled={saving}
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
  )
  const [doubt] = doubts
  const stop = () => setDoubts([])

  return (
    <PageBody
      action={
        <Flex display={['none', 'flex']} flexShrink={0} gap="16px">
          {deleteButton}
          {saveButton}
        </Flex>
      }
      back={{ href: listAddress, label: text.back }}
      narrow
      title={name ? text.settingsOf(name) : text.newTitle}
    >
      {changed && <LeaveGuard />}
      <Card gap="20px" title={text.basics}>
        <VStack gap="8px">
          {languages.length > 1 && (
            <>
              <Text color="$title" typography="body600">
                {text.name.label}
              </Text>
              <LanguageTabs
                label={text.name.label}
                onChange={setLanguage}
                states={{ ...text.states, draft: '', outdated: '' }}
                tabs={languages.map((code) => ({
                  locale: code,
                  state: draft.names[code]?.trim() ? 'complete' : 'missing',
                }))}
                value={language}
              />
            </>
          )}
          <TextField
            autoComplete="off"
            error={language === owner ? errors.name : undefined}
            hideLabel={languages.length > 1}
            id={FIELDS.name}
            label={text.name.label}
            maxLength={100}
            note={
              language === owner
                ? undefined
                : text.categories.fallback(nativeName(owner))
            }
            onChange={(event) => {
              if (language === owner) clearError('name')
              change({
                names: { ...draft.names, [language]: event.target.value },
              })
            }}
            placeholder={text.name.placeholder}
            value={draft.names[language] ?? ''}
          />
        </VStack>
        <TextField
          autoCapitalize="none"
          autoComplete="off"
          error={errors.slug}
          help={errors.slug ? undefined : text.address.help}
          id={FIELDS.slug}
          label={text.address.label}
          maxLength={101}
          onChange={(event) => {
            clearError('slug')
            change({ slug: event.target.value.replace(/^\/+/, '') })
          }}
          placeholder={text.address.placeholder}
          spellCheck={false}
          value={draft.slug && `/${draft.slug}`}
        />
      </Card>

      {oldSlugs.length > 0 && (
        <SideCard help={text.oldAddresses.help} title={text.oldAddresses.title}>
          <VStack as="ul" listStyle="none" m="0" p="0">
            {oldSlugs.map(({ slug, usedUntil }, index) => (
              <Flex
                key={slug}
                alignItems="center"
                as="li"
                borderTop={index ? 'solid 1px $borderLight' : 'none'}
                gap="8px"
                py="8px"
              >
                <VStack flex="1" gap="2px" minW="0">
                  <Text color="$text" overflowWrap="anywhere" typography="body">
                    /{slug}
                  </Text>
                  <Text color="$caption" typography="caption">
                    {text.oldAddresses.until(day.format(new Date(usedUntil)))}
                  </Text>
                </VStack>
                <IconButton
                  aria-label={text.oldAddresses.remove(`/${slug}`)}
                  onClick={() =>
                    change({
                      removedOldSlugs: [...draft.removedOldSlugs, slug],
                    })
                  }
                >
                  <XIcon aria-hidden="true" size={20} />
                </IconButton>
              </Flex>
            ))}
          </VStack>
        </SideCard>
      )}

      <Card title={text.writing.title}>
        <InfoTable>
          {row('categoriesEnabled', text.categories.label, {
            children: draft.categoriesEnabled && (
              <VStack gap="12px" pt="6px">
                {draft.categories.length > 0 && (
                  <CategoryRows
                    categories={draft.categories}
                    languages={languages}
                    onChange={setCategory}
                    onDelete={(one) =>
                      one.posts > 0 ? setRemoving(one) : removeCategory(one)
                    }
                    onMove={moveCategory}
                    text={text}
                  />
                )}
                <Flex>
                  <Button
                    icon={<PlusIcon aria-hidden="true" size={16} />}
                    id={ADD_CATEGORY}
                    onClick={() => setCategory('new')}
                    size="sm"
                    variant="secondary"
                  >
                    {text.categories.add}
                  </Button>
                </Flex>
              </VStack>
            ),
            help: text.categories.help,
            top: draft.categoriesEnabled,
          })}
          {row('attachmentsEnabled', text.writing.attachments, {
            children: draft.attachmentsEnabled && (
              <>
                <Flex alignItems="center" gap="12px">
                  <Box w="96px">
                    <TextInput
                      aria-describedby={
                        errors.megabytes
                          ? `${FIELDS.megabytes}-error`
                          : rowHelp('attachmentsEnabled')
                      }
                      aria-label={text.writing.megabytesOf}
                      id={FIELDS.megabytes}
                      inputMode="numeric"
                      invalid={Boolean(errors.megabytes)}
                      maxLength={3}
                      onChange={(event) => {
                        clearError('megabytes')
                        change({ attachmentMaxMb: event.target.value.trim() })
                      }}
                      value={draft.attachmentMaxMb}
                    />
                  </Box>
                  <Text color="$text" typography="body">
                    {text.writing.megabytes}
                  </Text>
                </Flex>
                {errors.megabytes && (
                  <Box flex="1 0 100%">
                    <FieldError id={FIELDS.megabytes}>
                      {errors.megabytes}
                    </FieldError>
                  </Box>
                )}
              </>
            ),
            help: text.writing.attachmentsHelp(MOST_MEGABYTES),
            on: text.writing.attachmentsOn,
          })}
          {row('pinningEnabled', text.writing.pinning, {
            help: text.writing.pinningHelp,
          })}
          {row('periodsEnabled', text.writing.periods, {
            help: text.writing.periodsHelp,
          })}
          {row('approvalEnabled', text.writing.approval, {
            help: text.writing.approvalHelp,
            onChange: (value) => void turnApproval(value),
          })}
          {row('public', text.writing.public, {
            help: text.writing.publicHelp,
            off: text.writing.publicOff,
            on: text.writing.public,
          })}
        </InfoTable>
      </Card>
      <BottomBar>
        {deleteButton}
        {saveButton}
      </BottomBar>

      {category && (
        <NamesDialog
          languages={languages}
          names={category === 'new' ? undefined : category.names}
          onClose={() => setCategory(null)}
          onSave={(names) => {
            saveCategory(names)
            return undefined
          }}
          taken={draft.categories
            .filter((one) => one !== category)
            .map((one) => one.names[owner] ?? '')}
          text={{
            ...text.categories,
            cancel: text.cancel,
            confirm: category === 'new' ? text.add : text.change,
            placeholders: { en: text.categories.placeholder },
            title:
              category === 'new' ? text.categories.add : text.categories.change,
          }}
        />
      )}
      {removing && (
        <Question
          cancel={text.cancel}
          confirm={text.delete}
          danger
          onClose={() => setRemoving(null)}
          onConfirm={() => {
            removeCategory(removing)
            setRemoving(null)
          }}
          title={text.categories.deleteTitle}
        >
          <VStack bg="$gray100" borderRadius="8px" px="16px" py="12px">
            <Text color="$title" overflowWrap="anywhere" typography="body600">
              {nameOf(removing.names, owner, owner)}
            </Text>
          </VStack>
          <Text color="$text" typography="body" wordBreak="keep-all">
            {text.categories.deleteText(removing.posts)}
          </Text>
        </Question>
      )}
      {alone && (
        <Question
          cancel={text.cancel}
          confirm={text.alone.confirm}
          onClose={() => setAlone(false)}
          onConfirm={() => {
            change({ approvalEnabled: true })
            setAlone(false)
          }}
          title={text.alone.title}
        >
          <Text color="$text" typography="body" wordBreak="keep-all">
            {text.alone.text}
          </Text>
          <Alert
            description={text.alone.note}
            title={text.alone.noteTitle}
            tone="warning"
          />
        </Question>
      )}
      {doubt === 'slug' && board && (
        <Question
          key="slug"
          cancel={text.cancel}
          confirm={text.save}
          onClose={stop}
          onConfirm={sure}
          title={text.slug.title}
        >
          <Text color="$text" typography="body" wordBreak="keep-all">
            {text.slug.text}
          </Text>
          <VStack>
            {[
              [text.slug.from, board.slug],
              [text.slug.to, draft.slug],
            ].map(([label, slug], index) => (
              <Flex
                key={label}
                borderTop={index ? 'solid 1px $borderLight' : 'none'}
                gap="16px"
                py="10px"
              >
                <Text
                  color="$caption"
                  flexShrink={0}
                  typography="body"
                  w="80px"
                >
                  {label}
                </Text>
                <Text color="$text" overflowWrap="anywhere" typography="body">
                  /{slug}
                </Text>
              </Flex>
            ))}
          </VStack>
          <VStack gap="8px">
            <Flex>
              <LabeledCheckbox checked={remember} onChange={setRemember}>
                {text.slug.remember}
              </LabeledCheckbox>
            </Flex>
            <Text color="$caption" typography="caption" wordBreak="keep-all">
              {text.slug.rememberHelp}
            </Text>
          </VStack>
        </Question>
      )}
      {doubt === 'approval' && (
        <Question
          key="approval"
          cancel={text.cancel}
          confirm={text.approvalOff.confirm}
          onClose={stop}
          onConfirm={sure}
          title={text.approvalOff.title}
        >
          <Text color="$text" typography="body" wordBreak="keep-all">
            {text.approvalOff.text(reviewPosts)}
          </Text>
        </Question>
      )}
      {doubt === 'hide' && (
        <Question
          key="hide"
          cancel={text.cancel}
          confirm={text.hide.confirm}
          onClose={stop}
          onConfirm={sure}
          title={text.hide.title}
        >
          <Text color="$text" typography="body" wordBreak="keep-all">
            {text.hide.text(publishedPosts)}
          </Text>
        </Question>
      )}
      {deleting && loaded && (
        <DeleteBoard
          board={loaded}
          busy={saving}
          name={name ?? ''}
          onClose={() => setDeleting(false)}
          onConfirm={() => void remove()}
          text={text}
        />
      )}
    </PageBody>
  )
}
