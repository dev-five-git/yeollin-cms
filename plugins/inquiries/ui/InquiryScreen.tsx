'use client'

import { Box, Flex, Text, VStack } from '@devup-ui/react'
import { ArrowCounterClockwiseIcon } from '@phosphor-icons/react/dist/ssr/ArrowCounterClockwise'
import { DotsThreeVerticalIcon } from '@phosphor-icons/react/dist/ssr/DotsThreeVertical'
import { TrashIcon } from '@phosphor-icons/react/dist/ssr/Trash'
import { WifiSlashIcon } from '@phosphor-icons/react/dist/ssr/WifiSlash'
import { useQuery, useQueryClient } from '@tanstack/react-query'
import { useRouter } from 'next/navigation'
import { useState } from 'react'

import { ActionSheet } from '@/components/common/ActionSheet'
import { Alert } from '@/components/common/Alert'
import { Badge } from '@/components/common/Badge'
import { Button } from '@/components/common/Button'
import { Card } from '@/components/common/Card'
import { LeaveGuard } from '@/components/common/LeaveGuard'
import { NameList } from '@/components/common/NameList'
import { Question } from '@/components/common/Question'
import { Skeleton } from '@/components/common/Skeleton'
import { ConflictCompare } from '@/components/content/ConflictCompare'
import { ConflictNotice } from '@/components/content/ConflictNotice'
import { useEditText } from '@/components/content/edit-text'
import { MissingRecord } from '@/components/error/MissingRecord'
import { PageBody } from '@/components/layout/PageBody'
import { ListMessage } from '@/components/list/ListMessage'
import { NotesCard } from '@/components/notes/NotesCard'
import { ContentRequestError } from '@/lib/content'
import { timeAt } from '@/lib/days'
import { useLocale } from '@/lib/locale'
import { mailStateQuery } from '@/lib/mail-state'
import { plainText } from '@/lib/rich-text'
import { useCurrentUser } from '@/lib/session'
import { siteQuery } from '@/lib/site'
import { showToast } from '@/lib/toast'

import { AnswerCard } from './AnswerCard'
import {
  type InquiryDetail,
  inquiryListKey,
  inquiryQuery,
  request,
} from './api'
import {
  type DetailText,
  detailText,
  draftWords,
  isOurOwn,
  savedAnswer,
} from './detail-text'
import { HandlingCard } from './HandlingCard'
import { inquiriesText } from './inquiries-text'
import { PersonCard } from './PersonCard'
import { QuestionCard } from './QuestionCard'
import { type Answering, type Asking, useAnswer } from './use-answer'
import { personName, STATE_TONES } from './words'

interface ScreenProps {
  /** ID, or the number that the activity log has. */
  id: string
  /** With the conditions that led here. */
  listAddress: string
  /** What to say about the inquiry once the list is there. */
  onGone: (tell: () => void) => void
}

/** An inquiry and its answers. Figma: EN-02 (10:34856 and 124:181478). */
export function InquiryScreen(props: ScreenProps) {
  const text = detailText(useLocale())
  const { data, error, refetch } = useQuery(inquiryQuery(props.id))
  const { listAddress } = props

  if (error instanceof ContentRequestError && error.status === 404) {
    return <MissingRecord listAddress={listAddress} text={text.missing} />
  }
  if (data) return <Screen {...props} detail={data} text={text} />
  return (
    <PageBody
      back={{ href: listAddress, label: text.back }}
      title={text.inquiry}
    >
      <Card>
        {error ? (
          <ListMessage
            failed
            icon={<WifiSlashIcon size={24} />}
            title={text.failed}
          >
            <Button
              icon={<ArrowCounterClockwiseIcon aria-hidden="true" size={20} />}
              onClick={() => void refetch()}
              variant="secondary"
            >
              {text.retry}
            </Button>
          </ListMessage>
        ) : (
          <Skeleton height="12px" width="320px" />
        )}
      </Card>
    </PageBody>
  )
}

function Screen({
  detail,
  id,
  listAddress,
  onGone,
  text,
}: ScreenProps & { detail: InquiryDetail; text: DetailText }) {
  const listText = inquiriesText(useLocale())
  const client = useQueryClient()
  const router = useRouter()
  const canSetUp = useCurrentUser()?.role === 'admin'
  const timeZone = useQuery(siteQuery).data?.timeZone ?? 'Asia/Seoul'
  const mail = useQuery(mailStateQuery).data
  const [menuOpen, setMenuOpen] = useState(false)
  const [deleting, setDeleting] = useState(false)
  const [busy, setBusy] = useState(false)

  /** Asking for the inquiry once more would be one more visit in the activity log. */
  const change = (next: (now: InquiryDetail) => Partial<InquiryDetail>) =>
    client.setQueryData(inquiryQuery(id).queryKey, (now) =>
      now ? { ...now, ...next(now) } : now,
    )
  const answering = useAnswer(detail, change, text)
  const { changed, failed, notice } = answering
  const { notes, people, replies, state, title } = detail

  const remove = async () => {
    if (busy) return
    setBusy(true)
    try {
      await request(`/${detail.id}`, 'DELETE')
    } catch (cause) {
      // Someone else was faster, or only the answer got lost.
      const gone = cause instanceof ContentRequestError && cause.status === 404
      if (!gone) {
        showToast(text.delete.failed, 'error')
        setBusy(false)
        return
      }
    }
    onGone(() => showToast(text.delete.done))
    router.push(listAddress)
    void client.invalidateQueries({ queryKey: inquiryListKey })
  }

  const off = mail === 'notSetUp' || mail === 'needsPassword' ? mail : undefined
  const first = replies.at(-1)
  return (
    <PageBody
      action={
        <>
          <Box display={['none', 'block']}>
            <Button
              aria-haspopup="dialog"
              icon={
                <Flex color="$caption">
                  <TrashIcon aria-hidden="true" size={20} />
                </Flex>
              }
              onClick={() => setDeleting(true)}
              variant="secondary"
            >
              {text.delete.label}
            </Button>
          </Box>
          <Box
            display={['block', 'none']}
            selectors={{ '& > button': { px: '13px' } }}
          >
            <Button
              aria-haspopup="dialog"
              aria-label={text.menuOf(title)}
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
                icon: <TrashIcon size={16} />,
                label: text.delete.label,
                onSelect: () => setDeleting(true),
              },
            ]}
            label={text.menuOf(title)}
            onClose={() => setMenuOpen(false)}
            open={menuOpen}
          />
        </>
      }
      back={{ href: listAddress, label: text.back }}
      badge={<Badge tone={STATE_TONES[state]}>{listText.states[state]}</Badge>}
      title={title}
    >
      {changed && !answering.busy && !busy && <LeaveGuard />}
      {off && !isOurOwn(failed?.failure ?? null) && (
        <Alert
          description={`${canSetUp ? text.mail[off].text : text.mail[off].ask} ${text.mail.kept}`}
          title={text.mail[off].title}
          tone="warning"
        />
      )}
      {failed && (
        <Alert
          description={`${text.cause(failed.failure)} ${text.failureHelp(failed.failure, canSetUp)}`}
          title={text.failureTitle}
          tone="error"
        />
      )}
      {notice === 'answered' && first && (
        <Alert
          description={text.answered.text(timeAt(first.createdAt, timeZone))}
          title={text.answered.title(
            personName(first.author, people, listText),
          )}
          tone="warning"
        />
      )}
      <Flex
        alignItems="stretch"
        flexDirection={['column', null, null, 'row']}
        gap={['16px', '24px']}
      >
        <VStack flex="1" gap={['16px', '24px']} minW="0">
          <QuestionCard detail={detail} text={text} timeZone={timeZone} />
          <AnswerCard
            answering={answering}
            canSend={!off}
            detail={detail}
            listText={listText}
            text={text}
            timeZone={timeZone}
          />
        </VStack>
        <VStack
          flexShrink={0}
          gap={['16px', '24px']}
          w={['100%', null, null, '400px']}
        >
          <PersonCard detail={detail} listText={listText} text={text} />
          <HandlingCard
            change={change}
            detail={detail}
            listText={listText}
            text={text}
          />
          <NotesCard
            about={{ inquiryId: detail.id }}
            // Asking for the inquiry itself would be on record.
            gone={{
              isSo: () =>
                request(`/answers/${detail.id}`).then(
                  () => false,
                  (cause) =>
                    cause instanceof ContentRequestError &&
                    cause.status === 404,
                ),
              text: text.handling.gone,
            }}
            notes={notes}
            onChange={(next) => change((now) => ({ notes: next(now.notes) }))}
            people={people}
            request={request}
            timeZone={timeZone}
          />
        </VStack>
      </Flex>
      {answering.asking && (
        <Ask
          answering={answering}
          asking={answering.asking}
          nameOf={(username) => personName(username, people, listText)}
          person={`${detail.name} · ${detail.email}`}
          text={text}
        />
      )}
      {deleting && (
        <Question
          busy={busy}
          cancel={text.cancel}
          confirm={text.delete.label}
          danger
          onClose={() => setDeleting(false)}
          onConfirm={() => void remove()}
          title={text.delete.title}
        >
          <NameList more={String} names={[title]} />
          <Text color="$text" typography="body" wordBreak="keep-all">
            {text.delete.text}
            {replies.some((own) => own.state === 'sending') &&
              ` ${text.delete.sending}`}
          </Text>
        </Question>
      )}
    </PageBody>
  )
}

/** Before a mail goes out twice, or a draft of someone else is lost. */
function Ask({
  answering: { save, send, sendOld, stopAsking, writing },
  asking,
  nameOf,
  person,
  text,
}: {
  answering: Answering
  asking: Asking
  nameOf: (username: string) => string
  person: string
  text: DetailText
}) {
  const { locale, text: editText } = useEditText()
  const [comparing, setComparing] = useState(false)
  if (asking.kind === 'restored') {
    const { reply } = asking
    return (
      <Question
        cancel={text.cancel}
        confirm={text.sendAgain}
        onClose={stopAsking}
        onConfirm={() =>
          void (reply ? sendOld(reply, true) : send(undefined, true))
        }
        title={text.restored.title}
      >
        <NameList more={String} names={[person]} />
        <Text color="$text" typography="body" wordBreak="keep-all">
          {text.restored.text}
        </Text>
      </Question>
    )
  }
  const { kind, now, sure } = asking
  const { draft } = now
  if (!draft) return null
  const saved = savedAnswer(locale)
  const dialog = {
    edits: [
      {
        at: draft.savedAt,
        by: nameOf(draft.savedBy),
        changed: saved,
        part: 'draft',
        saved,
      },
    ],
    onClose: stopAsking,
    onSave: () => void (kind === 'save' ? save(now) : send(now, sure)),
    text: draftWords(editText, kind, locale),
  }
  if (!comparing) {
    return <ConflictNotice {...dialog} onShow={() => setComparing(true)} />
  }
  const [latest, mine] = [draft.body, writing?.html ?? ''].map((html) =>
    plainText({ html }),
  )
  return (
    <ConflictCompare
      {...dialog}
      differences={
        latest === mine
          ? []
          : [{ label: text.answer, latest, mine, part: 'draft' }]
      }
    />
  )
}
