'use client'

import { Box, Grid, VStack } from '@devup-ui/react'
import { ArrowCounterClockwiseIcon } from '@phosphor-icons/react/dist/ssr/ArrowCounterClockwise'
import { EnvelopeSimpleIcon } from '@phosphor-icons/react/dist/ssr/EnvelopeSimple'
import { WifiSlashIcon } from '@phosphor-icons/react/dist/ssr/WifiSlash'
import { useQuery, useQueryClient } from '@tanstack/react-query'
import { useSearchParams } from 'next/navigation'

import { Button } from '@/components/common/Button'
import { Skeleton } from '@/components/common/Skeleton'
import { ListMessage } from '@/components/list/ListMessage'
import { useVisit } from '@/lib/leave'
import { useLocale } from '@/lib/locale'

import { MAIL_PATH, type MailTemplate, templatesQuery } from './api'
import { MailPage } from './MailPage'
import { mailsText } from './mails-text'
import { TemplateEditor } from './TemplateEditor'
import { TemplateList } from './TemplateList'

/** What each kind of mail says. Figma: EN-11 (10:35761). */
export function MailTemplates() {
  const text = mailsText(useLocale())
  const visit = useVisit()
  const client = useQueryClient()
  const chosen = useSearchParams().get('template')
  const { data, error, refetch } = useQuery(templatesQuery)

  const opened = data?.templates.find(({ id }) => id === chosen)
  // Beside the list there is always one of them.
  const shown = opened ?? data?.templates[0]
  const onSaved = (saved: MailTemplate) =>
    client.setQueryData(
      templatesQuery.queryKey,
      (now) =>
        now && {
          ...now,
          templates: now.templates.map((one) =>
            one.id === saved.id ? saved : one,
          ),
        },
    )
  const notice = data?.needsPassword
    ? { ...text.needsPassword, tone: 'error' as const }
    : data && !data.isSetUp
      ? { ...text.notSetUp, tone: 'warning' as const }
      : undefined

  return (
    <MailPage
      notice={
        notice && {
          description: notice.text,
          title: notice.title,
          tone: notice.tone,
        }
      }
      onBack={opened && (() => void visit(MAIL_PATH))}
      path={MAIL_PATH}
    >
      {shown ? (
        <Grid
          alignItems="start"
          gap="24px"
          // The narrower list leaves room for the name and the buttons in one row.
          gridTemplateColumns={[
            'minmax(0, 1fr)',
            '240px minmax(0, 1fr)',
            null,
            '280px minmax(0, 1fr)',
          ]}
        >
          <Box display={[opened ? 'none' : 'block', 'block']}>
            <TemplateList
              label={text.templates}
              shown={shown.id}
              templates={data?.templates ?? []}
            />
          </Box>
          <Box display={[opened ? 'block' : 'none', 'block']} minW="0">
            <TemplateEditor
              key={shown.id}
              canSend={Boolean(data?.isSetUp && !data.needsPassword)}
              onSaved={onSaved}
              template={shown}
              text={text}
            />
          </Box>
        </Grid>
      ) : (
        <Box
          bg="$containerBackground"
          border="solid 1px $borderLight"
          borderRadius="12px"
        >
          {data ? (
            <ListMessage
              icon={<EnvelopeSimpleIcon size={24} />}
              title={text.empty}
            />
          ) : error ? (
            <ListMessage
              failed
              icon={<WifiSlashIcon size={24} />}
              title={text.failed}
            >
              <Button
                icon={
                  <ArrowCounterClockwiseIcon aria-hidden="true" size={20} />
                }
                onClick={() => void refetch()}
                variant="secondary"
              >
                {text.retry}
              </Button>
            </ListMessage>
          ) : (
            <VStack p="24px">
              <Skeleton height="12px" width="320px" />
            </VStack>
          )}
        </Box>
      )}
    </MailPage>
  )
}
