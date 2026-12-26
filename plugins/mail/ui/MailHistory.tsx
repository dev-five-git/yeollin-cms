'use client'

import { Box, css, Flex, Text, VStack } from '@devup-ui/react'
import { ArrowCounterClockwiseIcon } from '@phosphor-icons/react/dist/ssr/ArrowCounterClockwise'
import { EnvelopeSimpleIcon } from '@phosphor-icons/react/dist/ssr/EnvelopeSimple'
import { MagnifyingGlassIcon } from '@phosphor-icons/react/dist/ssr/MagnifyingGlass'
import { WifiSlashIcon } from '@phosphor-icons/react/dist/ssr/WifiSlash'
import { useQuery, useQueryClient } from '@tanstack/react-query'
import Link from 'next/link'
import { usePathname, useRouter, useSearchParams } from 'next/navigation'
import { useState } from 'react'

import { Button } from '@/components/common/Button'
import { OffButton } from '@/components/common/OffButton'
import { Question } from '@/components/common/Question'
import { listText } from '@/components/list/list-text'
import { ListMessage } from '@/components/list/ListMessage'
import { ListPages } from '@/components/list/ListPages'
import { ListTools } from '@/components/list/ListTools'
import { ContentRequestError } from '@/lib/content'
import { PAGE_SIZES } from '@/lib/list-query'
import { useLocale } from '@/lib/locale'
import { showToast } from '@/lib/toast'

import {
  HISTORY_PATH,
  historyKey,
  historyQuery,
  type MailStatus,
  request,
  type SentMail,
} from './api'
import { historyText } from './history-text'
import { HistoryRows } from './HistoryRows'
import { MailPage } from './MailPage'
import { mailsText } from './mails-text'

const STATUSES: MailStatus[] = ['sent', 'sending', 'failed']
const PERIODS = [7, 30, 90]
const USUAL_DAYS = 30
/** As far as the history goes back. */
const ALL_DAYS = 90

/** Which mails were sent, and what became of them. Figma: EN-13 (10:36076). */
export function MailHistory() {
  const locale = useLocale()
  const text = historyText(locale)
  const words = listText(locale)
  const client = useQueryClient()
  const router = useRouter()
  const pathname = usePathname()
  const params = useSearchParams()
  /** Someone's address, which must not end up in the address of the page. */
  const [recipient, setRecipient] = useState('')
  /** Chosen while looking for someone. The period from before comes back afterwards. */
  const [narrowed, setNarrowed] = useState<number>()
  const [pageSize, setPageSize] = useState(PAGE_SIZES[0])
  const [asking, setAsking] = useState<SentMail>()
  const [sending, setSending] = useState('')

  const status = STATUSES.find((one) => one === params.get('status')) ?? ''
  const usual = recipient ? ALL_DAYS : USUAL_DAYS
  const chosen = PERIODS.find((days) => days === Number(params.get('days')))
  const days = (recipient ? narrowed : chosen) ?? usual
  const page = Math.max(1, Math.trunc(Number(params.get('page'))) || 1)

  const { data, error, isPlaceholderData, refetch } = useQuery(
    historyQuery({ days, page, pageSize, recipient, status }),
  )
  const total = data?.total ?? 0

  /** Other conditions start at the first page again. */
  const go = (next: { days?: string; page?: number; status?: string }) => {
    const search = new URLSearchParams()
    const wanted = {
      days: next.days ?? (chosen ? String(chosen) : ''),
      page: next.page && next.page > 1 ? String(next.page) : '',
      status: next.status ?? status,
    }
    for (const [name, value] of Object.entries(wanted)) {
      if (value) search.set(name, value)
    }
    const address = search.toString()
    if (address === params.toString()) return
    router.replace(address ? `${pathname}?${address}` : pathname)
  }
  const look = (address: string) => {
    if (address === recipient) return
    setRecipient(address)
    if (!address || !recipient) setNarrowed(undefined)
    if (page > 1) go({})
  }
  const filter = (values: Record<string, string>) => {
    const { days: period, search } = values
    const someone = search === undefined ? recipient : search
    if (search !== undefined) look(search)
    if (period !== undefined && someone) {
      setNarrowed(period ? Number(period) : undefined)
    }
    go({
      status: values.status,
      // The one from before is for when nobody is looked for anymore.
      ...(period !== undefined && !someone && { days: period }),
    })
  }

  const lastPage = Math.max(1, Math.ceil(total / pageSize))
  const beyond = Boolean(data && !isPlaceholderData && page > lastPage)

  const again = async (mail: SentMail) => {
    if (sending) return
    setAsking(undefined)
    setSending(mail.id)
    try {
      await request(`/messages/${mail.id}/send`, 'POST')
      showToast(text.again.sending)
    } catch (cause) {
      // Something else holds by now, which the list tells.
      const known = cause instanceof ContentRequestError && cause.status === 409
      if (!known) showToast(text.again.failed, 'error')
    }
    await client.invalidateQueries({ queryKey: historyKey })
    setSending('')
  }

  const againButton = (mail: SentMail) => {
    // Only what someone can still do leads there.
    if (mail.elsewhere && mail.status === 'failed') {
      const { page: href, text: words } = mail.elsewhere
      return (
        <Link
          className={css({
            _focusVisible: { boxShadow: '0 0 0 2px $primary', outline: 'none' },
            alignItems: 'center',
            borderRadius: '4px',
            color: '$link',
            display: 'inline-flex',
            minH: ['44px', '24px'],
            textDecoration: 'underline',
            typography: 'caption',
            wordBreak: 'keep-all',
          })}
          href={href}
        >
          {words[locale]}
        </Link>
      )
    }
    const why =
      mail.elsewhere?.text[locale] ??
      (mail.notAgain && text.notAgain[mail.notAgain])
    if (why) {
      return (
        <Text color="$caption" typography="caption" wordBreak="keep-all">
          {why}
        </Text>
      )
    }
    if (mail.status !== 'failed') return null
    // It would only fail again.
    const reason = data?.needsPassword
      ? text.again.needsPassword
      : data?.isSetUp
        ? undefined
        : text.again.notSetUp
    if (reason) {
      return (
        <OffButton
          icon={<ArrowCounterClockwiseIcon aria-hidden="true" size={16} />}
          reason={reason}
        >
          {text.again.label}
        </OffButton>
      )
    }
    return (
      <Button
        aria-busy={sending === mail.id}
        disabled={Boolean(sending)}
        icon={
          <Flex color="$caption">
            <ArrowCounterClockwiseIcon aria-hidden="true" size={16} />
          </Flex>
        }
        onClick={() => {
          if (mail.reason === 'restored') setAsking(mail)
          else void again(mail)
        }}
        size="sm"
        variant="secondary"
      >
        {text.again.label}
      </Button>
    )
  }

  const clearButton = (
    <Button
      onClick={() => {
        // The address stays, as it is what someone looks for.
        setNarrowed(undefined)
        go(recipient ? { status: '' } : { days: '', status: '' })
      }}
      variant="secondary"
    >
      {text.clear}
    </Button>
  )
  const isNarrow = status !== '' || days !== usual
  const message =
    error && !data ? (
      <ListMessage
        failed
        icon={<WifiSlashIcon size={24} />}
        title={words.failed}
      >
        <Button
          icon={<ArrowCounterClockwiseIcon aria-hidden="true" size={20} />}
          onClick={() => void refetch()}
          variant="secondary"
        >
          {words.retry}
        </Button>
      </ListMessage>
    ) : data && !data.any ? (
      <ListMessage icon={<EnvelopeSimpleIcon size={24} />} title={text.empty} />
    ) : data && total === 0 ? (
      <ListMessage
        icon={<MagnifyingGlassIcon size={24} />}
        title={recipient ? text.nobody.title : words.none}
      >
        {recipient && (
          <Text
            color="$caption"
            textAlign="center"
            typography="body"
            wordBreak="keep-all"
          >
            {text.nobody.text}
          </Text>
        )}
        {isNarrow && clearButton}
      </ListMessage>
    ) : null
  const notice = data?.needsPassword
    ? { ...text.needsPassword, tone: 'error' as const }
    : data && !data.isSetUp
      ? { ...text.notSetUp, tone: 'warning' as const }
      : undefined

  if (beyond) go({ page: lastPage })

  return (
    <MailPage
      notice={
        notice && {
          description: notice.text,
          title: notice.title,
          tone: notice.tone,
        }
      }
      path={HISTORY_PATH}
    >
      <VStack gap={['12px', '16px']}>
        {(!data || data.any) && (
          <ListTools
            filters={[
              {
                id: 'status',
                label: text.result,
                options: [
                  { label: text.everyResult, value: '' },
                  ...STATUSES.map((value) => ({
                    label: text.results[value],
                    value,
                  })),
                ],
                value: status,
              },
              {
                always: true,
                id: 'days',
                label: text.period,
                options: PERIODS.map((value) => ({
                  label: text.days[value],
                  value: value === usual ? '' : String(value),
                })),
                value: days === usual ? '' : String(days),
              },
            ]}
            onChange={filter}
            onSearch={look}
            placeholder={text.search}
            search={recipient}
          />
        )}
        {message ? (
          <Box
            bg="$containerBackground"
            border="solid 1px $borderLight"
            borderRadius="12px"
          >
            {message}
          </Box>
        ) : (
          <>
            {data && (
              <Text
                color="$caption"
                display={['block', 'none']}
                textAlign="right"
                typography="caption"
              >
                {text.total(total)}
              </Text>
            )}
            <Box
              aria-busy={!data || isPlaceholderData}
              opacity={isPlaceholderData ? 0.6 : 1}
            >
              <HistoryRows
                againButton={againButton}
                label={mailsText(locale).history}
                rows={data?.mails}
                text={text}
              />
            </Box>
            {data && (
              <ListPages
                onChange={(next) => go({ page: next })}
                onPageSize={(size) => {
                  setPageSize(size)
                  go({})
                }}
                page={page}
                pageSize={pageSize}
                total={total}
                totalText={text.total(total)}
              />
            )}
          </>
        )}
      </VStack>
      {asking && (
        <Question
          cancel={text.cancel}
          confirm={text.again.confirm}
          onClose={() => setAsking(undefined)}
          onConfirm={() => void again(asking)}
          title={text.again.title}
        >
          <Text
            color="$title"
            overflowWrap="anywhere"
            typography="body600"
            wordBreak="keep-all"
          >
            {asking.template?.[locale] ?? text.oldTemplate} · {asking.recipient}
          </Text>
          <Text color="$text" typography="body" wordBreak="keep-all">
            {text.again.text}
          </Text>
        </Question>
      )}
    </MailPage>
  )
}
