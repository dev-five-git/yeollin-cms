'use client'

import { Box, Flex, Text, VStack } from '@devup-ui/react'
import { ArrowCounterClockwiseIcon } from '@phosphor-icons/react/dist/ssr/ArrowCounterClockwise'
import { DotsThreeVerticalIcon } from '@phosphor-icons/react/dist/ssr/DotsThreeVertical'
import { useQuery } from '@tanstack/react-query'
import { useRef, useState } from 'react'
import { flushSync } from 'react-dom'

import { ActionMenu } from '@/components/common/ActionMenu'
import { Alert } from '@/components/common/Alert'
import { BottomBar } from '@/components/common/BottomBar'
import { Button } from '@/components/common/Button'
import { FieldError } from '@/components/common/Field'
import { LabeledCheckbox } from '@/components/common/LabeledCheckbox'
import { LeaveGuard } from '@/components/common/LeaveGuard'
import { Question } from '@/components/common/Question'
import { TextInput } from '@/components/common/TextField'
import {
  ConflictCompare,
  type Difference,
} from '@/components/content/ConflictCompare'
import { ConflictNotice } from '@/components/content/ConflictNotice'
import { pageEdits, useEditText } from '@/components/content/edit-text'
import { LanguageTabs } from '@/components/content/LanguageTabs'
import { contentText } from '@/components/content/list-words'
import { SideCard } from '@/components/content/SideCard'
import {
  type EditorHandle,
  RichTextEditor,
} from '@/components/editor/RichTextEditor'
import { ContentRequestError } from '@/lib/content'
import {
  type ContentConflict,
  type ContentEdit,
  languageName,
  nativeName,
  withNames,
} from '@/lib/content-edit'
import { timeAt } from '@/lib/days'
import { finishSyllable } from '@/lib/finish-syllable'
import { useLocale } from '@/lib/locale'
import { plainText } from '@/lib/rich-text'
import { siteQuery } from '@/lib/site'
import { dismissError, showToast } from '@/lib/toast'

import { type MailTemplate, type MailTranslation, request } from './api'
import type { MailsText } from './mails-text'
import {
  type Draft,
  type Errors,
  isBlank,
  problemsOf,
  sameText,
  shownDraft,
} from './template-draft'
import { TestMail } from './TestMail'
import { ValueChips } from './ValueChips'

const SUBJECT = 'mail-subject'
const BODY = 'mail-body'

interface Conflict {
  edits: ContentConflict[]
  language: string
  latest?: Difference[]
}

/** The words of one kind of mail in every language. Figma: 10:35761 and 280:121954. */
export function TemplateEditor({
  canSend,
  onSaved,
  template,
  text,
}: {
  /** Whether there is a server for a test. */
  canSend: boolean
  onSaved: (template: MailTemplate) => void
  template: MailTemplate
  text: MailsText
}) {
  const locale = useLocale()
  const timeZone = useQuery(siteQuery).data?.timeZone ?? 'Asia/Seoul'
  const { text: editText } = useEditText(text.noun)
  const { states } = contentText(locale, text.noun)
  /** As the server had it when the page was opened or saved. */
  const [saved, setSaved] = useState(template)
  const [others, setOthers] = useState<Record<string, MailTranslation>>({})
  const [drafts, setDrafts] = useState<Record<string, Draft>>({})
  const [openTab, setOpenTab] = useState<string>()
  const [version, setVersion] = useState(0)
  const [errors, setErrors] = useState<Errors>({})
  const [busy, setBusy] = useState(false)
  const [asking, setAsking] = useState<'first' | 'test'>()
  const [conflict, setConflict] = useState<Conflict>()
  const sending = useRef(false)
  const subject = useRef<HTMLInputElement>(null)
  const editor = useRef<EditorHandle>(null)
  /** Where a value goes that someone chooses. */
  const lastField = useRef<'body' | 'subject'>('body')

  const { values } = saved
  const owner = saved.languages[0].locale
  const tab = openTab ?? owner
  const own = others[tab]
  const storedOf = (code: string) => (code === owner ? saved : others[code])
  const shownOf = (code: string) => shownDraft(storedOf(code), values, locale)
  const draftOf = (code: string) => drafts[code] ?? shownOf(code)
  const draft = draftOf(tab)
  const changed = (code: string) => {
    const mine = drafts[code]
    if (!mine) return false
    const before = shownOf(code)
    return !sameText(mine, before) || mine.complete !== before.complete
  }
  const dirty = Object.keys(drafts).some(changed)
  const stateOf = (code: string) =>
    others[code]?.state ??
    saved.languages.find((one) => one.locale === code)?.state ??
    'missing'

  const first = saved.firstWords[tab]
  const firstDraft = first && {
    ...shownDraft({ ...first, fields: { body: first.body } }, values, locale),
    complete: draft.complete,
  }
  /** Nobody has written the default language, and no plugin has either. */
  const unwritten = tab === owner && stateOf(owner) === 'missing'
  const stand = unwritten ? saved.firstWords.en : undefined

  const write = (next: Partial<Draft>) => {
    setDrafts((now) => ({
      ...now,
      [tab]: { ...(now[tab] ?? shownOf(tab)), ...next },
    }))
    setErrors(({ body, subject: title }) => ({
      body: next.html === undefined ? body : undefined,
      subject: next.title === undefined ? title : undefined,
    }))
  }

  /** Shows what is wrong in a language, and whether something is. */
  const refuse = (code: string, whole: boolean) => {
    const found = problemsOf(draftOf(code), values, whole, locale, text)
    const count = Object.values(found).filter(Boolean).length
    setErrors(found)
    if (count === 0) {
      dismissError()
      return false
    }
    setOpenTab(code)
    showToast(text.check(count), 'error')
    // The tab may have to change first.
    requestAnimationFrame(() =>
      requestAnimationFrame(() =>
        found.subject ? subject.current?.focus() : editor.current?.focus(),
      ),
    )
    return true
  }

  const open = async (code: string) => {
    setErrors({})
    if (code !== owner && !others[code]) {
      try {
        const loaded = await load(code)
        setOthers((now) => ({ ...now, [code]: loaded }))
      } catch {
        showToast(text.loadFailed, 'error')
        return
      }
    }
    setOpenTab(code)
  }
  const load = (code: string) =>
    request<MailTranslation>(`/${saved.id}/translations/${code}`)

  /** What was sent is what the server has now. Other languages stay as they are. */
  const settle = (code: string) => {
    setDrafts(({ [code]: _, ...rest }) => rest)
    setVersion((now) => now + 1)
  }

  const save = async (seen?: Conflict) => {
    if (sending.current) return
    const codes = [owner, ...Object.keys(others)]
    if (
      codes.some(
        (code) =>
          // Nobody has to write a language that they have not touched.
          changed(code) &&
          refuse(code, code === owner || draftOf(code).complete),
      )
    ) {
      return
    }
    setConflict(undefined)
    sending.current = true
    setBusy(true)
    let about = owner
    /** The edit of someone else that people have decided to replace. */
    const known = (code: string, revision: number) =>
      (seen?.language === code && seen.edits[0]?.edit.revision) || revision
    const bodyOf = ({ html, title }: Draft) => ({
      fields: { body: { html } },
      title: title.trim(),
    })
    try {
      let now = saved
      if (changed(owner)) {
        now = await request<MailTemplate>(`/${saved.id}`, 'PUT', {
          ...bodyOf(draftOf(owner)),
          base: { content: known(owner, saved.contentEdit.revision) },
        })
        setSaved(now)
        settle(owner)
      }
      let changedAgain = false
      for (const [code, before] of Object.entries(others)) {
        // Saving a translation says that it fits the original again.
        const looked = code === tab && before.state === 'outdated'
        if (!changed(code) && !looked) continue
        about = code
        const mine = draftOf(code)
        // The original that this person has just saved is not news to them.
        const ours =
          before.sourceRevision === saved.sourceRevision &&
          now.sourceRevision <= saved.sourceRevision + 1
        const answer = await request<MailTranslation>(
          `/${saved.id}/translations/${code}`,
          'PUT',
          {
            ...bodyOf(mine),
            complete: mine.complete,
            revision: known(code, before.revision),
            sourceRevision: ours ? now.sourceRevision : before.sourceRevision,
          },
        )
        setOthers((all) => ({ ...all, [code]: answer }))
        settle(code)
        if (answer.textChangedAt) {
          changedAgain = true
          setOpenTab(code)
        }
      }
      // It tells how far every language is by now.
      now = await request<MailTemplate>(`/${saved.id}`)
      setSaved(now)
      onSaved(now)
      // The state of those that were open may be another one as well.
      const open = Object.keys(others)
      const fresh = await Promise.all(open.map(load))
      setOthers(Object.fromEntries(open.map((code, at) => [code, fresh[at]])))
      if (changedAgain) {
        showToast(text.savedButChanged(nativeName(owner)), 'info')
      } else showToast(text.saved)
    } catch (cause) {
      const body = cause instanceof ContentRequestError ? cause.body : {}
      if (body.code === 'EDIT_CONFLICT' && Array.isArray(body.conflicts)) {
        setOpenTab(about)
        setConflict({
          edits: await withNames(body.conflicts as ContentConflict[]),
          language: about,
        })
      } else showToast(text.saveFailed, 'error')
    }
    sending.current = false
    setBusy(false)
  }

  /** What someone else has saved, next to what is on the screen. */
  const compare = async ({ language }: Conflict) => {
    try {
      const latest =
        language === owner
          ? await request<MailTemplate>(`/${saved.id}`)
          : await load(language)
      const edit: ContentEdit =
        'contentEdit' in latest
          ? latest.contentEdit
          : {
              editedAt: latest.updatedAt,
              editedBy: latest.updatedBy,
              revision: latest.revision,
            }
      const [theirs, mine] = [
        shownDraft(latest, values, locale),
        draftOf(language),
      ]
      const rows = [
        { label: text.subject, latest: theirs.title, mine: mine.title },
        {
          label: text.body,
          latest: plainText(theirs),
          mine: plainText(mine),
        },
      ]
      setConflict({
        edits: await withNames([{ edit, part: 'content' }]),
        language,
        latest: rows
          .filter((row) => row.latest !== row.mine)
          .map((row) => ({ ...row, part: 'content' })),
      })
    } catch {
      setConflict(undefined)
      showToast(text.loadFailed, 'error')
    }
  }

  const insert = (value: string) => {
    const input = subject.current
    if (lastField.current === 'body' || !input) {
      editor.current?.insert(value)
      return
    }
    const [from, to] = [
      input.selectionStart ?? input.value.length,
      input.selectionEnd ?? input.value.length,
    ]
    finishSyllable(() => {
      flushSync(() =>
        write({
          title: input.value.slice(0, from) + value + input.value.slice(to),
        }),
      )
      input.focus()
      input.setSelectionRange(from + value.length, from + value.length)
    })
  }

  const errorsAt = (id: string, found?: string[]) =>
    found?.map((error, index) => (
      <FieldError key={error} id={`${id}-${index}`}>
        {error}
      </FieldError>
    ))
  const testButton = (
    <Button
      disabled={!canSend}
      onClick={() => {
        if (!refuse(tab, true)) setAsking('test')
      }}
      variant="secondary"
    >
      {text.test}
    </Button>
  )
  const saveButton = (
    <Button aria-busy={busy} disabled={busy} onClick={() => void save()}>
      {text.save}
    </Button>
  )
  const isFirst = Boolean(firstDraft && sameText(draft, firstDraft))
  const seen =
    conflict &&
    pageEdits(conflict.edits, languageName(conflict.language, locale), editText)

  return (
    <VStack gap={['16px', '24px']}>
      {dirty && !busy && <LeaveGuard />}
      <VStack
        as="section"
        bg="$containerBackground"
        border="solid 1px $borderLight"
        borderRadius="12px"
        gap="20px"
        p={['16px', '24px']}
      >
        <Flex alignItems="center" flexWrap={['nowrap', 'wrap']} gap="12px">
          <Text
            as="h2"
            color="$title"
            flex="1 1 auto"
            m="0"
            minW="0"
            typography="h3"
            wordBreak="keep-all"
          >
            {saved.name[locale]}
          </Text>
          <Flex flexWrap="wrap" gap="12px">
            {firstDraft && (
              <>
                <Box display={['none', null, null, 'block']}>
                  <Button
                    disabled={isFirst}
                    onClick={() => setAsking('first')}
                    variant="secondary"
                  >
                    {text.first.label}
                  </Button>
                </Box>
                <Box
                  display={['block', null, null, 'none']}
                  selectors={{ '& > button': { px: ['13px', '9px'] } }}
                >
                  <ActionMenu
                    actions={[
                      {
                        disabled: isFirst,
                        icon: <ArrowCounterClockwiseIcon size={20} />,
                        label: text.first.label,
                        onSelect: () => setAsking('first'),
                      },
                    ]}
                    id="template-more"
                    label={text.more}
                    width={220}
                  >
                    {(trigger) => (
                      <Button
                        {...trigger}
                        aria-label={text.more}
                        variant="secondary"
                      >
                        <DotsThreeVerticalIcon aria-hidden="true" size={20} />
                      </Button>
                    )}
                  </ActionMenu>
                </Box>
              </>
            )}
            <Flex display={['none', 'flex']} gap="12px">
              {testButton}
              {saveButton}
            </Flex>
          </Flex>
        </Flex>
        <Text color="$caption" typography="caption" wordBreak="keep-all">
          {saved.note[locale]}
        </Text>
        {saved.languages.length > 1 && (
          <LanguageTabs
            label={editTextLabel(locale)}
            onChange={(code) => void open(code)}
            states={states}
            tabs={saved.languages.map((one) => ({
              locale: one.locale,
              state: stateOf(one.locale),
            }))}
            value={tab}
          />
        )}
        {unwritten && (
          <Alert
            description={text.unwritten.text}
            title={text.unwritten.title}
            tone="info"
          />
        )}
        {own?.textChangedAt && (
          <Alert
            description={text.outdated.text(
              timeAt(own.textChangedAt, timeZone),
            )}
            title={text.outdated.title(nativeName(owner))}
            tone="warning"
          />
        )}
        <VStack gap="8px">
          <Text
            as="label"
            color="$title"
            htmlFor={SUBJECT}
            typography="body600"
          >
            {text.subject}
          </Text>
          <TextInput
            ref={subject}
            aria-describedby={errors.subject
              ?.map((_, index) => `${SUBJECT}-${index}-error`)
              .join(' ')}
            autoComplete="off"
            id={SUBJECT}
            invalid={Boolean(errors.subject)}
            onChange={({ currentTarget }) =>
              write({ title: currentTarget.value })
            }
            onFocus={() => {
              lastField.current = 'subject'
            }}
            placeholder={stand && shownDraftTitle(stand.title)}
            value={draft.title}
          />
          {errorsAt(SUBJECT, errors.subject)}
        </VStack>
        <VStack
          gap="8px"
          onFocus={() => {
            lastField.current = 'body'
          }}
        >
          <Text color="$title" id={BODY} typography="body600">
            {text.body}
          </Text>
          <RichTextEditor
            key={`${tab}-${version}`}
            ref={editor}
            describedBy={errors.body
              ?.map((_, index) => `${BODY}-${index}-error`)
              .join(' ')}
            invalid={Boolean(errors.body)}
            labelledBy={BODY}
            low
            onChange={({ html }) => write({ html })}
            placeholder={stand && shownDraftBody(stand.body)}
            value={{ html: draft.html }}
          />
          {errorsAt(BODY, errors.body)}
        </VStack>
        <ValueChips onInsert={insert} text={text} values={values} />
      </VStack>
      {own && (
        <SideCard title={text.complete.title(nativeName(tab))}>
          <VStack gap="8px">
            <Flex>
              <LabeledCheckbox
                checked={draft.complete}
                disabled={!draft.complete && isBlank(draft)}
                onChange={(complete) => write({ complete })}
              >
                {text.complete.label}
              </LabeledCheckbox>
            </Flex>
            <Text color="$caption" typography="caption" wordBreak="keep-all">
              {!draft.complete && isBlank(draft)
                ? text.complete.locked
                : template.inDefaultLanguage
                  ? text.complete.unused
                  : text.complete.help(languageName(owner, locale))}
            </Text>
          </VStack>
        </SideCard>
      )}
      <BottomBar>
        {testButton}
        {saveButton}
      </BottomBar>

      {asking === 'first' && firstDraft && (
        <Question
          cancel={text.cancel}
          confirm={text.first.confirm}
          onClose={() => setAsking(undefined)}
          onConfirm={() => {
            write(firstDraft)
            setVersion(version + 1)
            setAsking(undefined)
          }}
          title={text.first.title}
        >
          <Text color="$title" typography="body600" wordBreak="keep-all">
            {saved.name[locale]} · {nativeName(tab)}
          </Text>
          <Text color="$text" typography="body" wordBreak="keep-all">
            {text.first.text}
          </Text>
        </Question>
      )}
      {asking === 'test' && (
        <TestMail
          body={{
            template: {
              fields: { body: { html: draft.html } },
              id: saved.id,
              locale: tab,
              title: draft.title.trim(),
            },
          }}
          help={text.testHelp(languageName(tab, locale))}
          onClose={() => setAsking(undefined)}
        />
      )}
      {conflict && seen && !conflict.latest && (
        <ConflictNotice
          edits={seen}
          onClose={() => setConflict(undefined)}
          onSave={() => void save(conflict)}
          onShow={() => void compare(conflict)}
          text={editText}
        />
      )}
      {conflict?.latest && seen && (
        <ConflictCompare
          differences={conflict.latest}
          edits={seen}
          onClose={() => setConflict(undefined)}
          onSave={() => void save(conflict)}
          text={editText}
        />
      )}
    </VStack>
  )

  function shownDraftTitle(title: string) {
    return shownDraft({ fields: { body: { html: '' } }, title }, values, locale)
      .title
  }
  function shownDraftBody(body: { html: string }) {
    return plainText(
      shownDraft({ fields: { body }, title: '' }, values, locale),
    )
  }
}

const editTextLabel = (locale: string) =>
  locale === 'en' ? 'Languages' : '언어'
