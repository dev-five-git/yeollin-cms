'use client'

import { Box, Flex, Text, VStack } from '@devup-ui/react'
import { ArrowCounterClockwiseIcon } from '@phosphor-icons/react/dist/ssr/ArrowCounterClockwise'
import { FolderIcon } from '@phosphor-icons/react/dist/ssr/Folder'
import { PlusIcon } from '@phosphor-icons/react/dist/ssr/Plus'
import { WifiSlashIcon } from '@phosphor-icons/react/dist/ssr/WifiSlash'
import { useQuery, useQueryClient } from '@tanstack/react-query'
import { useRef, useState } from 'react'
import { flushSync } from 'react-dom'

import { ActionMenu } from '@/components/common/ActionMenu'
import { Badge } from '@/components/common/Badge'
import { BottomBar } from '@/components/common/BottomBar'
import { Button } from '@/components/common/Button'
import { Card } from '@/components/common/Card'
import { describedBy, Field, FieldError } from '@/components/common/Field'
import { LeaveGuard } from '@/components/common/LeaveGuard'
import { Skeleton } from '@/components/common/Skeleton'
import { Switch } from '@/components/common/Switch'
import { TextArea } from '@/components/common/TextArea'
import { TextField, TextInput } from '@/components/common/TextField'
import {
  ConflictCompare,
  type Difference,
} from '@/components/content/ConflictCompare'
import { ConflictNotice } from '@/components/content/ConflictNotice'
import { DeletedNotice } from '@/components/content/DeletedNotice'
import { LanguageTabs } from '@/components/content/LanguageTabs'
import { ErrorPage } from '@/components/error/ErrorPage'
import { PageBody } from '@/components/layout/PageBody'
import { listText } from '@/components/list/list-text'
import { ListMessage } from '@/components/list/ListMessage'
import {
  accountName,
  type ContentDeletion,
  nativeName,
  withNames,
} from '@/lib/content-edit'
import { useLocale } from '@/lib/locale'
import { useMakeOnce } from '@/lib/make-once'
import { useCurrentUser } from '@/lib/session'
import { siteLanguagesQuery } from '@/lib/site'
import { dismissError, showToast } from '@/lib/toast'

import {
  createForm,
  type FieldKind,
  type Form,
  type FormChanges,
  formQuery,
  FormRequestError,
  formsQuery,
  loadForm,
  updateForm,
} from './api'
import { ConsentWarning } from './ConsentWarning'
import { FieldList } from './FieldList'
import {
  conflictWords,
  differencesIn,
  type FormConflict,
  formEdits,
} from './form-conflict'
import {
  changedParts,
  changesOf,
  draftOf,
  type FormDraft,
  type Mistake,
  mistakesIn,
  MOST,
  NEW_KINDS,
  newDraft,
  newField,
  onlyParts,
  withoutConsent,
} from './form-draft'
import { defaultsFor, type FormText, formText } from './form-text'
import { KIND_ICONS } from './kinds'
import { NotifyField } from './NotifyField'
import { useHasSitePeriod } from './period-name'
import { PERIOD, PeriodField } from './PeriodField'
import { type PeriodNotice, usePeriodNotice } from './use-period-notice'

interface FormEditorProps {
  /** Empty for a new form. */
  id: string
  listAddress: string
  onClose: () => void
}

/** What a form asks for and how it answers. Figma: EN-04 (10:15266). */
export function FormEditor({ id, listAddress, onClose }: FormEditorProps) {
  const locale = useLocale()
  const text = formText(locale)
  const words = listText(locale)
  const languages = useQuery(siteLanguagesQuery)
  const form = useQuery({ ...formQuery(id), enabled: Boolean(id) })

  if (form.error instanceof FormRequestError && form.error.missing) {
    return <ErrorPage kind="missing" />
  }
  if (languages.data && (form.data || !id)) {
    return (
      <Editor
        form={form.data}
        languages={languages.data}
        listAddress={listAddress}
        onClose={onClose}
      />
    )
  }

  const failed = languages.isError || form.isError
  return (
    <PageBody
      back={{ href: listAddress, label: text.back }}
      title={id ? text.title : text.newForm}
    >
      <Box
        aria-busy={!failed}
        aria-label={failed ? undefined : words.loading}
        bg="$containerBackground"
        border="solid 1px $borderLight"
        borderRadius="12px"
        p={failed ? '0' : ['16px', '24px']}
      >
        {failed ? (
          <ListMessage
            failed
            icon={<WifiSlashIcon size={24} />}
            title={text.failed}
          >
            <Button
              icon={<ArrowCounterClockwiseIcon aria-hidden="true" size={20} />}
              onClick={() => {
                if (languages.isError) void languages.refetch()
                if (form.isError) void form.refetch()
              }}
              variant="secondary"
            >
              {words.retry}
            </Button>
          </ListMessage>
        ) : (
          <VStack gap="12px">
            {[0, 1, 2].map((row) => (
              <Skeleton key={row} height="66px" width="100%" />
            ))}
          </VStack>
        )}
      </Box>
    </PageBody>
  )
}

const focusOn = (id: string) => document.getElementById(id)?.focus()

/** A dialog gives the focus back to where it was once it is closed. */
function focusAfterDialogs(id: string) {
  requestAnimationFrame(() => {
    if (document.querySelector('dialog[open]')) focusAfterDialogs(id)
    else focusOn(id)
  })
}

function Editor({
  form,
  languages,
  listAddress,
  onClose,
}: Omit<FormEditorProps, 'id'> & { form?: Form; languages: string[] }) {
  const locale = useLocale()
  const text = formText(locale)
  const client = useQueryClient()
  const [owner] = languages
  const defaults = defaultsFor(owner)
  const [start, setStart] = useState(() =>
    form ? draftOf(form, owner) : newDraft(owner, defaults.message),
  )
  const [draft, setDraft] = useState(start)
  const [open, setOpen] = useState('')
  const [language, setLanguage] = useState(owner)
  // Controls that were wrong when someone last saved. Others are left alone
  // until then.
  const [refused, setRefused] = useState<string[]>([])
  const [taken, setTaken] = useState('')
  const [outrun, setOutrun] = useState<'alone' | 'withOthers'>()
  const [asking, setAsking] = useState(false)
  const [conflict, setConflict] = useState<{
    /** Once someone wants to compare. */
    differences?: Difference[]
    items: FormConflict[]
  } | null>(null)
  const [deletion, setDeletion] = useState<ContentDeletion | null>(null)
  /** The numbers have to be there before it can be saved. */
  const [saving, setSaving] = useState<'checking' | 'saving'>()
  const sending = useRef(false)
  const once = useMakeOnce<FormChanges>(formsQuery.queryKey)
  /** ID of a new one that the server has, although its answer got lost. */
  const made = useRef<string>(undefined)

  const before = changesOf(start, languages)
  const changes = changesOf(draft, languages)
  const parts = changedParts(before, changes, languages)
  const changed = parts.length > 0
  const mistakes = mistakesIn(draft, owner, taken)
  const isAdmin = useCurrentUser()?.role === 'admin'
  const { isSeen, notice, siteMonths } = usePeriodNotice(
    form,
    start.period,
    draft.period,
    text.period,
  )
  const followsSite = useHasSitePeriod(siteMonths)
  const errorOf = (id: string) => {
    const mistake = mistakes.find((item) => item.id === id)
    if (!mistake || !refused.includes(id)) return
    const { reason, value } = mistake
    return text.errors[reason] + (value ? ` '${value}'` : '')
  }

  const change = (next: Partial<FormDraft>) =>
    setDraft((current) => ({ ...current, ...next }))

  const refuse = (found: Mistake[]) => {
    const [first] = found
    flushSync(() => {
      setRefused(found.map(({ id }) => id))
      if (first.field) setOpen(first.field)
      if (first.id === 'form-message') setLanguage(owner)
    })
    focusOn(first.id)
    showToast(text.check(found.length), 'error')
  }

  /** `seen` are edits of others that may be replaced. */
  const send = async (seen: FormConflict[] = []) => {
    if (sending.current) return
    sending.current = true
    setSaving('checking')
    setConflict(null)
    try {
      if (!(await isSeen())) {
        // The button may be far away, so it would look as if it was saved.
        showToast(text.period.stopped, 'info')
        focusAfterDialogs(PERIOD)
        showPeriod()
        sending.current = false
        setSaving(undefined)
        return
      }
      setSaving('saving')
      if (!form) {
        await once.make(changes, {
          changed: (sent, now) =>
            onlyParts(now, changedParts(sent, now, languages), languages),
          create: createForm,
          goOn: async (id, since, sent) => {
            made.current = id
            const now = await loadForm(id)
            const latest = changesOf(draftOf(now, owner), languages)
            // An edit that an earlier request has made is not one of someone else.
            const isMine = (part: string) =>
              sent.some(
                (one) => !changedParts(one, latest, languages).includes(part),
              )
            const known = (part: string) =>
              seen.find((item) => item.part === part)?.edit ??
              (isMine(part) ? now.edits[part] : undefined)
            // Also what is empty again, as in a new form.
            const touched = new Set(
              sent.flatMap((one) => changedParts(one, changes, languages)),
            )
            const base = [...touched].map((part) => [
              part,
              known(part)?.revision ?? 0,
            ])
            return updateForm(id, since, Object.fromEntries(base))
          },
        })
      } else if (changed) {
        const base = Object.fromEntries(
          parts.map((part) => [
            part,
            (seen.find((item) => item.part === part)?.edit ?? form.edits[part])
              ?.revision ?? 0,
          ]),
        )
        await updateForm(form.id, onlyParts(changes, parts, languages), base)
      }
      // The list is not on the page yet, and would show what it had before.
      await client.invalidateQueries({
        queryKey: formsQuery.queryKey,
        refetchType: 'all',
      })
      showToast(text.saved)
      onClose()
    } catch (cause) {
      const failure = cause instanceof FormRequestError ? cause : undefined
      if (failure?.code === 'FORM_NAME_IN_USE') {
        setTaken(changes.name)
        refuse(mistakesIn(draft, owner, changes.name))
      } else if (failure?.code === 'HAS_RESPONSES' && form) {
        await giveBackPeriod(form.id)
      } else if (!(await explain(cause))) {
        showToast(text.saveFailed, 'error')
      }
      sending.current = false
      setSaving(undefined)
    }
  }

  /** What is about it comes up below the field, which may be far from the button. */
  const showPeriod = () =>
    requestAnimationFrame(() =>
      document
        .getElementById(`${PERIOD}-part`)
        // Leaves the end of small screens to the message.
        ?.scrollIntoView({ block: 'start' }),
    )

  /** The first response was faster, and responses that are gone do not come back. */
  const giveBackPeriod = async (id: string) => {
    const latest = await loadForm(id).catch(() => undefined)
    const period = latest?.period ?? start.period
    flushSync(() => {
      setStart((current) => ({ ...current, period }))
      change({ period })
      setOutrun(parts.length > 1 ? 'withOthers' : 'alone')
    })
    showPeriod()
  }

  /** True if a dialog explains why it was not saved. */
  const explain = async (cause: unknown) => {
    if (!(cause instanceof FormRequestError)) return false
    const { body, code } = cause
    if (code === 'EDIT_CONFLICT') {
      setConflict({ items: await withNames(body.conflicts as FormConflict[]) })
      return true
    }
    if (code === 'DELETED') {
      setDeletion({
        deletedAt: String(body.deletedAt),
        deletedBy: await accountName(String(body.deletedBy)),
      })
      return true
    }
    return false
  }

  const compare = async () => {
    const id = form?.id ?? made.current
    if (!id || !conflict) return
    try {
      const latest = await loadForm(id)
      const shown = conflict.items.map(({ part }) => part)
      setConflict({
        differences: differencesIn(
          shown,
          changes,
          changesOf(draftOf(latest, owner), languages),
          languages,
          followsSite,
          locale,
        ),
        // The comparison names the edits that it shows, not the ones before.
        items: await withNames(
          shown.map((part) => ({ edit: latest.edits[part], part })),
        ),
      })
    } catch (cause) {
      setConflict(null)
      if (!(await explain(cause))) showToast(text.failed, 'error')
    }
  }

  const save = () => {
    if (sending.current) return
    if (mistakes.length > 0) return refuse(mistakes)
    setRefused([])
    dismissError()
    const edited =
      JSON.stringify(before.fields) !== JSON.stringify(changes.fields)
    if (edited && withoutConsent(draft.fields).length > 0) setAsking(true)
    else void send()
  }

  const addField = (kind: FieldKind) => {
    if (draft.fields.length >= MOST.fields) {
      return showToast(text.tooManyFields, 'error')
    }
    const field = newField(kind, defaults.consent)
    flushSync(() => {
      change({ fields: [...draft.fields, field] })
      setOpen(field.id)
    })
    focusAfterDialogs(`${field.id}-label`)
  }

  const saveButton = (
    <Button
      aria-busy={Boolean(saving)}
      disabled={Boolean(saving)}
      onClick={save}
    >
      {saving === 'checking' ? text.checking : text.save}
    </Button>
  )
  const noFields = errorOf('add-field')

  return (
    <PageBody
      action={
        <Flex display={['none', 'flex']} flexShrink={0}>
          {saveButton}
        </Flex>
      }
      back={{ href: listAddress, label: text.back }}
      badge={
        form && (
          <Badge tone={form.enabled ? 'success' : 'neutral'}>
            {form.enabled ? text.receiving : text.closed}
          </Badge>
        )
      }
      title={form?.name ?? text.newForm}
    >
      {changed && <LeaveGuard />}
      <Flex
        alignItems={['stretch', 'flex-start']}
        flexDirection={['column', 'row']}
        flexWrap={['nowrap', 'wrap']}
        gap={['16px', '24px']}
      >
        {/* The settings go below where both do not fit side by side. */}
        <VStack
          as="section"
          bg="$containerBackground"
          border="solid 1px $borderLight"
          borderRadius="12px"
          flex={['0 0 auto', '999 1 480px']}
          gap="12px"
          minW="0"
          p={['16px', '24px']}
        >
          <Flex alignItems="center" gap="12px">
            <Text as="h2" color="$title" flex="1" m="0" typography="h3">
              {text.fields}
            </Text>
            <ActionMenu
              actions={NEW_KINDS.map((kind) => {
                const KindIcon = KIND_ICONS[kind]
                return {
                  icon: <KindIcon size={20} />,
                  label: text.kinds[kind],
                  onSelect: () => addField(kind),
                }
              })}
              id="add-field"
              label={text.addField}
              width={242}
            >
              {(trigger) => (
                <Button
                  {...trigger}
                  icon={
                    <Flex color="$caption">
                      <PlusIcon aria-hidden="true" size={16} />
                    </Flex>
                  }
                  size="sm"
                  variant="secondary"
                >
                  {text.addField}
                </Button>
              )}
            </ActionMenu>
          </Flex>
          {draft.fields.length > 0 ? (
            <FieldList
              consent={defaults.consent}
              errorOf={errorOf}
              fields={draft.fields}
              olderKind={(id) =>
                start.fields.some(
                  (field) => field.id === id && field.kind === 'checkbox',
                )
              }
              onChange={(next) => {
                const old = draft.fields.find(({ id }) => id === next.id)
                // The places of the others are not the same anymore.
                if (old && old.options.length > next.options.length) {
                  setRefused(
                    refused.filter(
                      (id) => !id.startsWith(`${next.id}-option-`),
                    ),
                  )
                }
                change({
                  fields: draft.fields.map((field) =>
                    field.id === next.id ? next : field,
                  ),
                })
              }}
              onMove={(from, to) =>
                flushSync(() =>
                  setDraft((current) => {
                    const fields = [...current.fields]
                    fields.splice(to, 0, ...fields.splice(from, 1))
                    return { ...current, fields }
                  }),
                )
              }
              onOpen={setOpen}
              onRemove={(id) => {
                change({
                  fields: draft.fields.filter((item) => item.id !== id),
                })
                // The button that was pressed is gone.
                focusOn('add-field')
              }}
              open={open}
              text={text}
              wrong={mistakes.flatMap(({ field, id }) =>
                field && refused.includes(id) ? [field] : [],
              )}
            />
          ) : (
            <ListMessage
              icon={<FolderIcon size={24} />}
              title={text.noFields}
            />
          )}
          {noFields && <FieldError id="add-field">{noFields}</FieldError>}
        </VStack>
        <Box flex={['0 0 auto', '1 1 400px']} minW="0">
          <Settings
            draft={draft}
            errorOf={errorOf}
            language={language}
            languages={languages}
            notice={notice}
            onChange={change}
            onLanguage={setLanguage}
            outrun={outrun}
            periodLocked={
              Boolean(outrun) || (!isAdmin && Boolean(form?.submissionCount))
            }
            siteMonths={siteMonths}
            text={text}
          />
        </Box>
      </Flex>
      <BottomBar>{saveButton}</BottomBar>
      {asking && (
        <ConsentWarning
          names={withoutConsent(draft.fields)}
          onAdd={() => {
            flushSync(() => setAsking(false))
            addField('consent')
          }}
          onClose={() => setAsking(false)}
          onSave={() => {
            setAsking(false)
            void send()
          }}
          text={text.consent}
        />
      )}
      {conflict && !conflict.differences && (
        <ConflictNotice
          edits={formEdits(conflict.items, languages, locale)}
          onClose={() => setConflict(null)}
          onSave={() => void send(conflict.items)}
          onShow={() => void compare()}
          text={conflictWords(locale)}
        />
      )}
      {conflict?.differences && (
        <ConflictCompare
          differences={conflict.differences}
          edits={formEdits(conflict.items, languages, locale)}
          onClose={() => setConflict(null)}
          onSave={() => void send(conflict.items)}
          text={conflictWords(locale)}
        />
      )}
      {deletion && (
        <DeletedNotice
          deletion={deletion}
          onClose={() => setDeletion(null)}
          onLeave={onClose}
          text={conflictWords(locale)}
        />
      )}
    </PageBody>
  )
}

function Settings({
  draft,
  errorOf,
  language,
  languages,
  onChange,
  onLanguage,
  notice,
  outrun,
  periodLocked,
  siteMonths,
  text,
}: {
  draft: FormDraft
  errorOf: (id: string) => string | undefined
  language: string
  languages: string[]
  onChange: (next: Partial<FormDraft>) => void
  onLanguage: (language: string) => void
  notice?: PeriodNotice
  outrun?: 'alone' | 'withOthers'
  periodLocked: boolean
  siteMonths?: number | null
  text: FormText
}) {
  const limit = {
    error: errorOf('form-limit'),
    help: text.limitHelp,
    id: 'form-limit',
    label: text.limit,
  }
  const several = languages.length > 1
  return (
    <Card gap="20px" title={text.settings}>
      <TextField
        autoComplete="off"
        error={errorOf('form-name')}
        id="form-name"
        label={text.name}
        maxLength={MOST.name}
        onChange={(event) => onChange({ name: event.target.value })}
        placeholder={text.nameHint}
        value={draft.name}
      />
      <TextArea
        id="form-description"
        label={text.description}
        maxLength={MOST.description}
        onChange={(description) => onChange({ description })}
        optional={text.optional}
        value={draft.description}
      />
      <VStack gap="8px">
        <Text
          as="label"
          color="$title"
          htmlFor="form-message"
          typography="body600"
        >
          {text.message}
        </Text>
        {several && (
          <LanguageTabs
            label={text.language}
            onChange={onLanguage}
            states={text.states}
            tabs={languages.map((code) => ({
              locale: code,
              state: draft.messages[code]?.trim() ? 'complete' : 'missing',
            }))}
            value={language}
          />
        )}
        <TextArea
          error={
            language === languages[0] ? errorOf('form-message') : undefined
          }
          hideLabel
          id="form-message"
          label={
            several ? `${text.message} (${nativeName(language)})` : text.message
          }
          maxLength={MOST.message}
          onChange={(message) =>
            onChange({ messages: { ...draft.messages, [language]: message } })
          }
          value={draft.messages[language] ?? ''}
        />
      </VStack>
      <NotifyField
        error={errorOf('form-notify')}
        onChange={(notify) => onChange({ notify })}
        text={text}
        value={draft.notify}
      />
      <PeriodField
        locked={periodLocked}
        notice={notice}
        onChange={(period) => onChange({ period })}
        outrun={outrun}
        siteMonths={siteMonths}
        text={text}
        value={draft.period}
      />
      <Field {...limit}>
        <Flex alignItems="center" gap="8px">
          <Box w="96px">
            <TextInput
              aria-describedby={describedBy(limit)}
              autoComplete="off"
              id="form-limit"
              inputMode="numeric"
              invalid={Boolean(limit.error)}
              onChange={(event) => onChange({ limit: event.target.value })}
              value={draft.limit}
            />
          </Box>
          <Text color="$text" typography="body">
            {text.limitUnit}
          </Text>
        </Flex>
      </Field>
      <VStack gap="8px">
        <VStack>
          <Text color="$title" typography="body600">
            {text.open}
          </Text>
          <Text color="$caption" typography="caption">
            {text.openHelp}
          </Text>
        </VStack>
        <Flex>
          <Switch
            checked={draft.enabled}
            label={text.openSwitch}
            onChange={(enabled) => onChange({ enabled })}
          >
            {text.openSwitch}
          </Switch>
        </Flex>
      </VStack>
    </Card>
  )
}
