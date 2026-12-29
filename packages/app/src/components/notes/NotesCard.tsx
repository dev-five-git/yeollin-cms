'use client'

import { Flex, Text, VStack } from '@devup-ui/react'
import { useState } from 'react'

import { Button } from '@/components/common/Button'
import { Card } from '@/components/common/Card'
import { LeaveGuard } from '@/components/common/LeaveGuard'
import { Question } from '@/components/common/Question'
import { TextArea } from '@/components/common/TextArea'
import type { EntryRequest } from '@/components/entry/request'
import { ContentRequestError } from '@/lib/content'
import { timeAt } from '@/lib/days'
import { useLocale } from '@/lib/locale'
import { changedFields, useMakeOnce } from '@/lib/make-once'
import { useCurrentUser } from '@/lib/session'
import { showToast } from '@/lib/toast'

import { notesText } from './notes-text'

const MOST_LETTERS = 1000
const NEW_NOTE = 'new-note'
const EDITED_NOTE = 'edited-note'

export interface Note {
  /** Username. Empty if the account is long gone. */
  author: string
  createdAt: string
  editedAt: string | null
  id: number
  text: string
}

/** What administrators write for each other about someone. Figma: MD-06 (292:155588). */
export function NotesCard({
  about,
  gone,
  notes,
  onChange,
  people,
  request,
  timeZone,
}: {
  /** What they are about, as the server wants it with a new one. */
  about: Record<string, string>
  /** What to say once someone has deleted what they are about. */
  gone?: { isSo: () => Promise<boolean>; text: string }
  /** The oldest first. */
  notes: Note[]
  /**
   * Changes them on the screen. Asking the server for all of it once more would be one more
   * visit in the activity log.
   */
  onChange: (next: (notes: Note[]) => Note[]) => void
  /** Names of administrators, by their usernames. */
  people: Record<string, string>
  /** Has them at `/notes`. */
  request: EntryRequest
  timeZone: string
}) {
  const text = notesText(useLocale())
  const user = useCurrentUser()
  const [written, setWritten] = useState('')
  const [edited, setEdited] = useState<{ id: number; text: string }>()
  const [deleting, setDeleting] = useState<Note>()
  const [missing, setMissing] = useState<string>()
  const [busy, setBusy] = useState(false)
  const once = useMakeOnce<Record<string, string>>()

  /** Answers whether it went well. */
  const send = async (work: () => Promise<void>, failed: string) => {
    if (busy) return false
    setBusy(true)
    try {
      await work()
      return true
    } catch (cause) {
      const missing =
        cause instanceof ContentRequestError && cause.status === 404
      const isGone = missing && (await gone?.isSo())
      showToast(isGone && gone ? gone.text : failed, 'error')
      return false
    } finally {
      setBusy(false)
    }
  }
  const refuse = (id: string, value: string) => {
    if (value.trim()) return false
    setMissing(id)
    document.getElementById(id)?.focus()
    return true
  }

  const add = async () => {
    if (refuse(NEW_NOTE, written)) return
    // Once it is saved the field is empty again, and that is no mistake.
    setMissing(undefined)
    const done = await send(async () => {
      const note = await once.make(
        { ...about, text: written },
        {
          changed: changedFields,
          create: (wanted, number) =>
            request<Note>('/notes', 'POST', wanted, number),
          goOn: (id) =>
            request<Note>(`/notes/${id}`, 'PATCH', { text: written }),
        },
      )
      // It may be there already, if only the answer got lost.
      onChange((all) => [...all.filter(({ id }) => id !== note.id), note])
    }, text.addFailed)
    if (done) setWritten('')
  }
  const save = async () => {
    if (!edited || refuse(EDITED_NOTE, edited.text)) return
    const done = await send(async () => {
      const note = await request<Note>(`/notes/${edited.id}`, 'PATCH', {
        text: edited.text,
      })
      onChange((all) => all.map((one) => (one.id === note.id ? note : one)))
    }, text.saveFailed)
    if (done) setEdited(undefined)
  }
  const remove = async ({ id }: Note) => {
    const done = await send(async () => {
      await request(`/notes/${id}`, 'DELETE')
      onChange((all) => all.filter((one) => one.id !== id))
    }, text.deleteFailed)
    if (done) {
      setDeleting(undefined)
      showToast(text.deleted)
      document.getElementById(NEW_NOTE)?.focus()
    }
  }

  const changed =
    written.trim() !== '' ||
    (edited !== undefined &&
      edited.text !== notes.find(({ id }) => id === edited.id)?.text)

  return (
    <Card title={text.title}>
      {changed && !busy && <LeaveGuard />}
      {notes.length === 0 ? (
        <Text color="$caption" typography="body">
          {text.empty}
        </Text>
      ) : (
        <VStack as="ul" gap="16px" listStyle="none" m="0" p="0">
          {notes.map((note) => {
            const open = edited?.id === note.id
            return (
              <VStack
                key={note.id}
                as="li"
                borderTop="solid 1px $borderLight"
                gap="6px"
                py="12px"
              >
                <Flex alignItems="center" gap="8px">
                  <Text
                    color="$title"
                    overflowWrap="anywhere"
                    typography="body600"
                  >
                    {people[note.author] ??
                      (note.author && note.author === user?.username
                        ? (user.name ?? note.author)
                        : note.author || text.goneAccount)}
                  </Text>
                  <Text
                    color="$caption"
                    flex="1"
                    typography="caption"
                    wordBreak="keep-all"
                  >
                    {timeAt(note.createdAt, timeZone)}
                    {note.editedAt && ` · ${text.edited}`}
                  </Text>
                  {note.author === user?.username && !open && (
                    <Flex flexShrink={0} gap="8px">
                      <Button
                        disabled={busy}
                        onClick={() => {
                          setMissing(undefined)
                          setEdited({ id: note.id, text: note.text })
                        }}
                        size="sm"
                        variant="secondary"
                      >
                        {text.edit}
                      </Button>
                      <Button
                        aria-haspopup="dialog"
                        disabled={busy}
                        onClick={() => setDeleting(note)}
                        size="sm"
                        variant="dangerSecondary"
                      >
                        {text.delete}
                      </Button>
                    </Flex>
                  )}
                </Flex>
                {open ? (
                  <>
                    <TextArea
                      error={
                        missing === EDITED_NOTE && !edited.text.trim()
                          ? text.missing
                          : undefined
                      }
                      hideLabel
                      id={EDITED_NOTE}
                      label={text.label}
                      maxLength={MOST_LETTERS}
                      onChange={(value) =>
                        setEdited({ id: note.id, text: value })
                      }
                      value={edited.text}
                    />
                    <Flex gap="8px">
                      <Button
                        onClick={() => setEdited(undefined)}
                        variant="secondary"
                      >
                        {text.cancel}
                      </Button>
                      <Button
                        aria-busy={busy}
                        disabled={busy}
                        onClick={() => void save()}
                      >
                        {text.save}
                      </Button>
                    </Flex>
                  </>
                ) : (
                  <Text
                    color="$text"
                    overflowWrap="anywhere"
                    typography="body"
                    whiteSpace="pre-line"
                    wordBreak="keep-all"
                  >
                    {note.text}
                  </Text>
                )}
              </VStack>
            )
          })}
        </VStack>
      )}
      <TextArea
        error={
          missing === NEW_NOTE && !written.trim() ? text.missing : undefined
        }
        hideLabel
        id={NEW_NOTE}
        label={text.label}
        maxLength={MOST_LETTERS}
        onChange={setWritten}
        placeholder={text.example}
        value={written}
      />
      <Flex>
        <Button
          aria-busy={busy}
          disabled={busy}
          onClick={() => void add()}
          variant="secondary"
        >
          {text.add}
        </Button>
      </Flex>
      {deleting && (
        <Question
          busy={busy}
          cancel={text.cancel}
          confirm={text.delete}
          danger
          onClose={() => setDeleting(undefined)}
          onConfirm={() => void remove(deleting)}
          title={text.deleteTitle}
        >
          <Text
            bg="$gray100"
            borderRadius="8px"
            color="$title"
            overflowWrap="anywhere"
            px="16px"
            py="12px"
            typography="body600"
            whiteSpace="pre-line"
          >
            {deleting.text}
          </Text>
          <Text color="$text" typography="body" wordBreak="keep-all">
            {text.deleteText}
          </Text>
        </Question>
      )}
    </Card>
  )
}
