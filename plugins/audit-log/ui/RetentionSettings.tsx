'use client'

import { Box, Flex, Text, VStack } from '@devup-ui/react'
import { ArrowCounterClockwiseIcon } from '@phosphor-icons/react/dist/ssr/ArrowCounterClockwise'
import { WifiSlashIcon } from '@phosphor-icons/react/dist/ssr/WifiSlash'
import { useQuery, useQueryClient } from '@tanstack/react-query'
import { useState } from 'react'

import { BottomBar } from '@/components/common/BottomBar'
import { Button } from '@/components/common/Button'
import { Card } from '@/components/common/Card'
import { FormRow } from '@/components/common/FormRow'
import { InfoTable } from '@/components/common/InfoTable'
import { LeaveGuard } from '@/components/common/LeaveGuard'
import {
  Modal,
  ModalActions,
  ModalBody,
  useCloseModal,
} from '@/components/common/Modal'
import { SelectField } from '@/components/common/SelectField'
import { Skeleton } from '@/components/common/Skeleton'
import { PageBody } from '@/components/layout/PageBody'
import { ListMessage } from '@/components/list/ListMessage'
import { savedNotice } from '@/components/settings/saved-notice'
import { useLocale } from '@/lib/locale'
import { showToast } from '@/lib/toast'

import {
  auditListKey,
  countExpiring,
  type Retention,
  retentionQuery,
  saveRetention,
} from './api'
import { type RetentionText, retentionText } from './retention-text'

const CHOICES: Record<keyof Retention, number[]> = {
  accessYears: [1, 2, 3],
  changeYears: [3, 5],
}
const KINDS = ['accessYears', 'changeYears'] as const

/** For how many years records are kept. Figma: 238:63300. */
export function RetentionSettings() {
  const locale = useLocale()
  const text = retentionText(locale)
  const client = useQueryClient()
  const { data, error, refetch } = useQuery(retentionQuery)
  // Only what someone changed.
  const [changes, setChanges] = useState<Partial<Retention>>({})
  const [saving, setSaving] = useState(false)
  /** How many records are deleted if someone goes on. */
  const [records, setRecords] = useState(0)

  const draft = data && { ...data, ...changes }
  const changed = draft && KINDS.some((kind) => draft[kind] !== data[kind])
  const shorter = draft ? KINDS.filter((kind) => draft[kind] < data[kind]) : []

  const store = async () => {
    if (!data || !draft) return
    setRecords(0)
    setSaving(true)
    try {
      const { others, settings } = await saveRetention(data, draft)
      client.setQueryData(retentionQuery.queryKey, settings)
      setChanges({})
      void client.invalidateQueries({ queryKey: auditListKey })
      showToast(savedNotice(locale, others))
    } catch {
      showToast(text.saveFailed, 'error')
    }
    setSaving(false)
  }

  const save = async () => {
    if (!draft || saving) return
    if (shorter.length > 0) {
      setSaving(true)
      try {
        const expiring = await countExpiring(draft)
        if (expiring > 0) return setRecords(expiring)
      } catch {
        return showToast(text.saveFailed, 'error')
      } finally {
        setSaving(false)
      }
    }
    await store()
  }

  const saveButton = (
    <Button
      aria-busy={saving}
      disabled={!draft || saving}
      onClick={() => void save()}
    >
      {text.save}
    </Button>
  )

  return (
    <PageBody
      action={
        <Flex display={['none', 'flex']} flexShrink={0}>
          {saveButton}
        </Flex>
      }
      back={{ href: '/settings/plugins', label: text.back }}
      narrow
      title={text.title}
    >
      {changed && <LeaveGuard />}
      <Card>
        {error && !data ? (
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
        ) : draft ? (
          <InfoTable>
            {KINDS.map((kind) => (
              <FormRow
                key={kind}
                help={text.choices(CHOICES[kind].map(text.years))}
                id={kind}
                label={text[kind]}
              >
                <Box w={['100%', '160px']}>
                  <SelectField
                    hideLabel
                    id={kind}
                    label={text[kind]}
                    onChange={(value) =>
                      setChanges({ ...changes, [kind]: Number(value) })
                    }
                    // Sites from before may keep them for another time.
                    options={[...new Set([...CHOICES[kind], data[kind]])]
                      .sort((a, b) => a - b)
                      .map((years) => ({
                        label: text.years(years),
                        value: String(years),
                      }))}
                    value={String(draft[kind])}
                  />
                </Box>
              </FormRow>
            ))}
          </InfoTable>
        ) : (
          <Box h={['298px', '178px']}>
            <Skeleton height="100%" width="100%" />
          </Box>
        )}
      </Card>
      <BottomBar>{saveButton}</BottomBar>
      {records > 0 && draft && (
        <Modal
          describedBy="shorten"
          onClose={() => setRecords(0)}
          role="alertdialog"
          title={text.confirmTitle}
        >
          <ModalBody id="shorten">
            <VStack
              bg="$gray100"
              borderRadius="8px"
              gap="4px"
              px="16px"
              py="12px"
            >
              {shorter.map((kind) => (
                <Text key={kind} color="$title" typography="body600">
                  {text.change(
                    text[kind],
                    text.years(data[kind]),
                    text.years(draft[kind]),
                  )}
                </Text>
              ))}
            </VStack>
            <Text color="$text" typography="body" wordBreak="keep-all">
              {text.deleted(
                shorter.length === 1
                  ? text.years(draft[shorter[0]])
                  : undefined,
                records,
              )}
            </Text>
            <Text color="$caption" typography="caption" wordBreak="keep-all">
              {text.undone}
            </Text>
          </ModalBody>
          <ShortenActions onConfirm={() => void store()} text={text} />
        </Modal>
      )}
    </PageBody>
  )
}

function ShortenActions({
  onConfirm,
  text,
}: {
  onConfirm: () => void
  text: RetentionText
}) {
  return (
    <ModalActions>
      <Button onClick={useCloseModal()} variant="secondary">
        {text.cancel}
      </Button>
      <Button onClick={onConfirm} variant="danger">
        {text.confirm}
      </Button>
    </ModalActions>
  )
}
