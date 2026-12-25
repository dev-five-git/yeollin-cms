'use client'

import { Flex, Text, VStack } from '@devup-ui/react'
import { useQueryClient } from '@tanstack/react-query'
import { useState } from 'react'

import { Button } from '@/components/common/Button'
import { Card } from '@/components/common/Card'
import { LeaveGuard } from '@/components/common/LeaveGuard'
import { Question } from '@/components/common/Question'
import { TextArea } from '@/components/common/TextArea'
import { timeAt } from '@/lib/days'
import { changedFields, useMakeOnce } from '@/lib/make-once'
import { useCurrentUser } from '@/lib/session'
import { showToast } from '@/lib/toast'

import { type MemberDetail, type MemberNote, memberQuery, request } from './api'
import type { DetailText } from './detail-text'
import type { MembersText } from './members-text'

const MOST_LETTERS = 1000
const NEW_NOTE = 'new-note'
const EDITED_NOTE = 'edited-note'

/** What administrators write for each other about someone. Figma: MD-06 (292:155588). */
export function NotesCard({
  detail,
  text,
  timeZone,
  words,
}: {
  detail: MemberDetail
  text: MembersText
  timeZone: string
  words: DetailText
}) {
  const { member, notes, people } = detail
  const own = words.notes
  const client = useQueryClient()
  const user = useCurrentUser()
  const [written, setWritten] = useState('')
  const [edited, setEdited] = useState<{ id: number; text: string }>()
  const [deleting, setDeleting] = useState<MemberNote>()
  const [missing, setMissing] = useState<string>()
  const [busy, setBusy] = useState(false)
  // Asking for the member once more would be one more visit in the activity log.
  const once = useMakeOnce<{ memberId: string; text: string }>()

  /** Without asking for the member once more, which the activity log would keep. */
  const change = (next: (notes: MemberNote[]) => MemberNote[]) =>
    client.setQueryData(memberQuery(member.id).queryKey, (now) =>
      now ? { ...now, notes: next(now.notes) } : now,
    )
  /** Answers whether it went well. */
  const send = async (work: () => Promise<void>, failed: string) => {
    if (busy) return false
    setBusy(true)
    try {
      await work()
      return true
    } catch {
      showToast(failed, 'error')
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
    const done = await send(async () => {
      const note = await once.make(
        { memberId: member.id, text: written },
        {
          changed: changedFields,
          create: (wanted, number) =>
            request<MemberNote>('/notes', 'POST', wanted, number),
          goOn: (id) =>
            request<MemberNote>(`/notes/${id}`, 'PATCH', { text: written }),
        },
      )
      // It may be there already, if only the answer got lost.
      change((all) => [...all.filter(({ id }) => id !== note.id), note])
    }, own.addFailed)
    if (done) setWritten('')
  }
  const save = async () => {
    if (!edited || refuse(EDITED_NOTE, edited.text)) return
    const done = await send(async () => {
      const note = await request<MemberNote>(`/notes/${edited.id}`, 'PATCH', {
        text: edited.text,
      })
      change((all) => all.map((one) => (one.id === note.id ? note : one)))
    }, own.saveFailed)
    if (done) setEdited(undefined)
  }
  const remove = async ({ id }: MemberNote) => {
    const done = await send(async () => {
      await request(`/notes/${id}`, 'DELETE')
      change((all) => all.filter((one) => one.id !== id))
    }, own.deleteFailed)
    if (done) {
      setDeleting(undefined)
      showToast(own.deleted)
      document.getElementById(NEW_NOTE)?.focus()
    }
  }

  const changed =
    written.trim() !== '' ||
    (edited !== undefined &&
      edited.text !== notes.find(({ id }) => id === edited.id)?.text)

  return (
    <Card title={own.title}>
      {changed && !busy && <LeaveGuard />}
      {notes.length === 0 ? (
        <Text color="$caption" typography="body">
          {own.empty}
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
                      (note.author === user?.username && user.name
                        ? user.name
                        : note.author)}
                  </Text>
                  <Text
                    color="$caption"
                    flex="1"
                    typography="caption"
                    wordBreak="keep-all"
                  >
                    {timeAt(note.createdAt, timeZone)}
                    {note.editedAt && ` · ${own.edited}`}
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
                        {own.edit}
                      </Button>
                      <Button
                        aria-haspopup="dialog"
                        disabled={busy}
                        onClick={() => setDeleting(note)}
                        size="sm"
                        variant="dangerSecondary"
                      >
                        {own.delete}
                      </Button>
                    </Flex>
                  )}
                </Flex>
                {open ? (
                  <>
                    <TextArea
                      error={
                        missing === EDITED_NOTE && !edited.text.trim()
                          ? own.missing
                          : undefined
                      }
                      hideLabel
                      id={EDITED_NOTE}
                      label={own.label}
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
                        {own.save}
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
          missing === NEW_NOTE && !written.trim() ? own.missing : undefined
        }
        hideLabel
        id={NEW_NOTE}
        label={own.label}
        maxLength={MOST_LETTERS}
        onChange={setWritten}
        placeholder={own.example}
        value={written}
      />
      <Flex>
        <Button
          aria-busy={busy}
          disabled={busy}
          onClick={() => void add()}
          variant="secondary"
        >
          {own.add}
        </Button>
      </Flex>
      {deleting && (
        <Question
          busy={busy}
          cancel={text.cancel}
          confirm={own.delete}
          danger
          onClose={() => setDeleting(undefined)}
          onConfirm={() => void remove(deleting)}
          title={own.deleteTitle}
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
            {own.deleteText}
          </Text>
        </Question>
      )}
    </Card>
  )
}
