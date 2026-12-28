'use client'

import { Box, Flex, Text, VStack } from '@devup-ui/react'
import { ArrowCounterClockwiseIcon } from '@phosphor-icons/react/dist/ssr/ArrowCounterClockwise'
import { WifiSlashIcon } from '@phosphor-icons/react/dist/ssr/WifiSlash'
import { useQuery, useQueryClient } from '@tanstack/react-query'
import { useState } from 'react'

import { BottomBar } from '@/components/common/BottomBar'
import { Button } from '@/components/common/Button'
import { Card } from '@/components/common/Card'
import { FieldError } from '@/components/common/Field'
import { FormRow, rowHelp } from '@/components/common/FormRow'
import { InfoTable } from '@/components/common/InfoTable'
import { LeaveGuard } from '@/components/common/LeaveGuard'
import { SelectField } from '@/components/common/SelectField'
import { Skeleton } from '@/components/common/Skeleton'
import { Switch } from '@/components/common/Switch'
import { TextInput } from '@/components/common/TextField'
import { PageBody } from '@/components/layout/PageBody'
import { ListMessage } from '@/components/list/ListMessage'
import { savedNotice } from '@/components/settings/saved-notice'
import { useLocale } from '@/lib/locale'
import { duration } from '@/lib/lock'
import { currentUserQuery } from '@/lib/session'
import {
  changedSettings,
  othersChanged,
  type SettingChanges,
  withChanges,
} from '@/lib/settings'
import { showToast } from '@/lib/toast'

import { accessText } from './access-text'
import { rangeKey } from './address-range'
import {
  type AddressMistake,
  AllowedAddresses,
  NEW_ADDRESS,
} from './AllowedAddresses'
import { LockOutWarning } from './LockOutWarning'
import {
  type AllowedAddress,
  FAILURES,
  IDLE_MINUTES,
  LOCK_MINUTES,
  MOST_ADDRESSES,
  saveSecurity,
  securityQuery,
  type SecuritySettings,
} from './security-api'

const FAILURES_ID = 'max-failures'
const NOTHING: AllowedAddress = { note: '', range: '' }

/** The number of failures is text while someone types it. */
type Draft = Omit<SecuritySettings, 'maxFailures'> & { maxFailures: string }

interface Edit {
  changes: Partial<Draft>
  /** The settings that the changes were made to, whatever others save since. */
  opened: SecuritySettings
  /** What others changed was loaded already, because the server refused to save. */
  others?: boolean
}

const draftOf = (settings: SecuritySettings): Draft => ({
  ...settings,
  maxFailures: String(settings.maxFailures),
})

const fits = (failures: string) =>
  /^\d+$/.test(failures) &&
  Number(failures) >= FAILURES.least &&
  Number(failures) <= FAILURES.most

/** Where and how administrators sign in. Figma: SE-02 (10:17461). */
export function AccessSecurity() {
  const locale = useLocale()
  const text = accessText(locale)
  const client = useQueryClient()
  const { data, error, refetch } = useQuery(securityQuery)
  // Nothing until someone changes something.
  const [edit, setEdit] = useState<Edit | null>(null)
  const [entry, setEntry] = useState(NOTHING)
  const [mistake, setMistake] = useState<AddressMistake>()
  const [failuresRefused, setFailuresRefused] = useState(false)
  const [saving, setSaving] = useState(false)
  /** What would lock this browser out, until someone decides. */
  const [risky, setRisky] = useState<SettingChanges | null>(null)

  const opened = edit?.opened ?? data?.settings
  const saved = opened && draftOf(opened)
  const draft = saved && { ...saved, ...edit?.changes }
  const changed =
    draft &&
    ((draft.limitAddresses && entry.range.trim() !== '') ||
      JSON.stringify(draft) !== JSON.stringify(saved))

  const change = (next: Partial<Draft>) => {
    if (opened) {
      setEdit({ ...edit, changes: { ...edit?.changes, ...next }, opened })
    }
  }

  /** The list with what is typed, or what is wrong with it. */
  const withEntry = (
    addresses: AllowedAddress[],
  ): AddressMistake | AllowedAddress[] => {
    const range = entry.range.trim()
    const key = rangeKey(range)
    if (key === null) return 'format'
    if (addresses.some((address) => rangeKey(address.range) === key)) {
      return 'taken'
    }
    if (addresses.length >= MOST_ADDRESSES) return 'many'
    return [...addresses, { note: entry.note.trim(), range }]
  }

  const add = (addresses: AllowedAddress[]) => {
    const next = withEntry(addresses)
    if (typeof next === 'string') {
      setMistake(next)
    } else {
      change({ allowedAddresses: next })
      setEntry(NOTHING)
      setMistake(undefined)
    }
    document.getElementById(NEW_ADDRESS)?.focus()
  }

  /** Show the list that the server refused if it is not the one on screen. */
  const catchUp = async (settings: SettingChanges) => {
    const latest = (await refetch()).data?.settings
    if (!latest || !opened || !othersChanged(opened, latest, {})) return
    const changes = draftOf(withChanges(latest, settings))
    setEdit({ changes, opened: latest, others: true })
    setEntry(NOTHING)
  }

  const send = async (settings: SettingChanges, lockMeOut: boolean) => {
    if (!opened) return
    setSaving(true)
    try {
      const answer = await saveSecurity(settings, lockMeOut)
      if (answer === 'lockedOut') {
        await catchUp(settings)
        setRisky(settings)
      } else if (answer === 'empty') {
        await catchUp(settings)
        setMistake(answer)
        showToast(text.check(1), 'error')
        document.getElementById(NEW_ADDRESS)?.focus()
      } else {
        client.setQueryData(securityQuery.queryKey, answer)
        // What someone changed in the meantime is not saved yet.
        setEdit((now) => (now === edit ? null : now))
        setEntry((now) => (now === entry ? NOTHING : now))
        const others =
          edit?.others || othersChanged(opened, answer.settings, settings)
        showToast(savedNotice(locale, others))
        // It tells how long the page may sit unused. Someone who locked
        // themselves out is told so now, rather than at the next click.
        void client.invalidateQueries({ queryKey: currentUserQuery.queryKey })
      }
    } catch {
      showToast(text.saveFailed, 'error')
    }
    setSaving(false)
  }

  const save = () => {
    if (!draft || !opened || saving) return
    // An address that is typed but not added yet is meant to be saved as well,
    // unless it is folded away.
    const maxFailures = draft.maxFailures.trim()
    const empty = draft.limitAddresses && draft.allowedAddresses.length === 0
    const typed = draft.limitAddresses && entry.range.trim() !== ''
    const addresses = typed
      ? withEntry(draft.allowedAddresses)
      : // Someone else may have added to the list, so the server tells if not.
        empty && !fits(maxFailures)
        ? 'empty'
        : draft.allowedAddresses
    const wrong = [
      typeof addresses === 'string' && NEW_ADDRESS,
      !fits(maxFailures) && FAILURES_ID,
    ].filter((id) => id !== false)
    setMistake(typeof addresses === 'string' ? addresses : undefined)
    setFailuresRefused(!fits(maxFailures))
    if (typeof addresses === 'string' || wrong.length > 0) {
      showToast(text.check(wrong.length), 'error')
      document.getElementById(wrong[0])?.focus()
      return
    }
    const now = {
      ...draft,
      allowedAddresses: addresses,
      maxFailures: Number(maxFailures),
    }
    void send(changedSettings(opened, now), false)
  }

  const saveButton = (
    <Button aria-busy={saving} disabled={!draft || saving} onClick={save}>
      {text.save}
    </Button>
  )
  const minutes = (choices: number[]) =>
    choices.map((choice) => ({
      label: duration(choice, locale),
      value: String(choice),
    }))

  return (
    <PageBody
      action={
        <Flex display={['none', 'flex']} flexShrink={0}>
          {saveButton}
        </Flex>
      }
      narrow
      title={text.title}
    >
      {changed && <LeaveGuard />}
      {error && !data ? (
        <Card>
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
        </Card>
      ) : draft && data ? (
        <>
          <AllowedAddresses
            addresses={draft.allowedAddresses}
            entry={entry}
            limited={draft.limitAddresses}
            mistake={mistake}
            onAdd={() => add(draft.allowedAddresses)}
            onDelete={(gone) =>
              change({
                allowedAddresses: draft.allowedAddresses.filter(
                  (address) => address !== gone,
                ),
              })
            }
            onEntry={(next) => {
              setEntry(next)
              setMistake(undefined)
            }}
            onLimit={(limitAddresses) => {
              change({ limitAddresses })
              setMistake(undefined)
            }}
            text={text.addresses}
            yourAddress={data.yourAddress}
          />
          <Card>
            <InfoTable>
              <FormRow
                help={text.failures.help}
                id={FAILURES_ID}
                label={text.failures.label}
              >
                <Flex alignItems="center" gap="8px">
                  <Box flexShrink={0} w="96px">
                    <TextInput
                      aria-describedby={
                        failuresRefused
                          ? `${rowHelp(FAILURES_ID)} ${FAILURES_ID}-error`
                          : rowHelp(FAILURES_ID)
                      }
                      autoComplete="off"
                      id={FAILURES_ID}
                      inputMode="numeric"
                      invalid={failuresRefused}
                      onChange={({ currentTarget }) => {
                        change({ maxFailures: currentTarget.value })
                        setFailuresRefused(false)
                      }}
                      onKeyDown={({ key, nativeEvent }) => {
                        if (key === 'Enter' && !nativeEvent.isComposing) save()
                      }}
                      value={draft.maxFailures}
                    />
                  </Box>
                  <Text color="$text" flexShrink={0} typography="body">
                    {text.failures.unit}
                  </Text>
                </Flex>
                {failuresRefused && (
                  <FieldError id={FAILURES_ID}>
                    {text.failures.error}
                  </FieldError>
                )}
              </FormRow>
              <FormRow id="lock-minutes" label={text.lock}>
                <Box w={['100%', '160px']}>
                  <SelectField
                    hideLabel
                    id="lock-minutes"
                    label={text.lock}
                    onChange={(value) => change({ lockMinutes: Number(value) })}
                    options={minutes(LOCK_MINUTES)}
                    value={String(draft.lockMinutes)}
                  />
                </Box>
              </FormRow>
              <FormRow
                help={text.idle.help}
                id="idle-minutes"
                label={text.idle.label}
              >
                <Box w={['100%', '160px']}>
                  <SelectField
                    hideLabel
                    id="idle-minutes"
                    label={text.idle.label}
                    onChange={(value) => change({ idleMinutes: Number(value) })}
                    options={minutes(IDLE_MINUTES)}
                    value={String(draft.idleMinutes)}
                  />
                </Box>
              </FormRow>
              <FormRow
                group="switch"
                help={
                  data.accountsWithoutOtp > 0
                    ? text.otp.waiting(data.accountsWithoutOtp)
                    : text.otp.nobodyLeft
                }
                id="require-otp"
                label={text.otp.label}
              >
                <Switch
                  checked={draft.requireOtp}
                  label={text.otp.label}
                  onChange={(requireOtp) => change({ requireOtp })}
                  words={text.otp}
                />
              </FormRow>
            </InfoTable>
          </Card>
        </>
      ) : (
        <VStack gap={['16px', '24px']}>
          <Skeleton height="223px" width="100%" />
          <Skeleton height="361px" width="100%" />
        </VStack>
      )}
      <BottomBar>{saveButton}</BottomBar>
      {risky && data && (
        <LockOutWarning
          address={data.yourAddress}
          onClose={() => setRisky(null)}
          onSave={() => void send(risky, true)}
          text={text.lockOut}
        />
      )}
    </PageBody>
  )
}
