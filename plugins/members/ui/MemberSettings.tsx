'use client'

import { Box, Text, VStack } from '@devup-ui/react'
import { useQuery, useQueryClient } from '@tanstack/react-query'
import { useState } from 'react'

import { Alert } from '@/components/common/Alert'
import { Card } from '@/components/common/Card'
import { FieldError } from '@/components/common/Field'
import { FormRow, rowHelp } from '@/components/common/FormRow'
import { InfoTable } from '@/components/common/InfoTable'
import { Question } from '@/components/common/Question'
import { RadioGroup } from '@/components/common/RadioGroup'
import { Switch } from '@/components/common/Switch'
import { TextInput } from '@/components/common/TextField'
import { MenuCard } from '@/components/settings/MenuCard'
import { savedNotice } from '@/components/settings/saved-notice'
import { SettingsBody } from '@/components/settings/SettingsBody'
import { useInMenu } from '@/components/settings/use-in-menu'
import { ContentRequestError } from '@/lib/content'
import { useLocale } from '@/lib/locale'
import { mailStateQuery } from '@/lib/mail-state'
import { useNumbers } from '@/lib/make-once'
import { saveSettings, SettingsError } from '@/lib/settings'
import { dismissError, showToast } from '@/lib/toast'

import { memberListKey, request } from './api'
import { hasEdits, kindChanges, type KindEdits, NO_EDITS } from './kinds-draft'
import { KindsCard } from './KindsCard'
import { membersText } from './members-text'
import { RETURN_URL, ReturnUrlsCard } from './ReturnUrlsCard'
import { ServiceDialog } from './ServiceDialog'
import { ServicesCard } from './ServicesCard'
import {
  type KindSetting,
  kindsQuery,
  type MemberService,
  servicesQuery,
  type Settings,
  settingsQuery,
} from './settings-api'
import { settingsText } from './settings-text'

const RESET_URL = 'reset-url'
const SIGN_UP = 'sign-up'

/** What the page or the server finds, with the field that it is about. */
const FIELDS = {
  NO_WAY_TO_JOIN: SIGN_UP,
  RESET_URL_FORMAT: RESET_URL,
  RESET_URL_IN_USE: RESET_URL,
  RESET_URL_MISSING: RESET_URL,
  RETURN_URL_FORMAT: RETURN_URL,
  RETURN_URL_IN_USE: RETURN_URL,
  RETURN_URL_MISSING: RETURN_URL,
  RETURN_URL_TWICE: RETURN_URL,
}
type Problem = keyof typeof FIELDS

const isPage = (url: string) => /^https:\/\/[^\s/?#@]+([/?][^\s#]*)?$/.test(url)
/** A site on the same computer is only for trying things out. */
const isReturnUrl = (url: string) =>
  isPage(
    url.replace(/^http:\/\/(?=(localhost|127\.0\.0\.1)([:/?]|$))/, 'https://'),
  )

/** How people join, and what kinds of members there are. Figma: MB-04 (54:29437). */
export function MemberSettings() {
  const locale = useLocale()
  const text = settingsText(locale)
  const names = membersText(locale).services
  const client = useQueryClient()
  const inMenu = useInMenu('members')
  const settings = useQuery(settingsQuery)
  const services = useQuery(servicesQuery)
  const kinds = useQuery(kindsQuery)
  const mail = useQuery(mailStateQuery).data
  /** The settings that the changes were made to, whatever others save since. */
  const [edit, setEdit] = useState<{
    changes: Partial<Settings>
    opened: Settings
  } | null>(null)
  const [typedUrl, setTypedUrl] = useState('')
  const [kindEdits, setKindEdits] = useState<KindEdits>(NO_EDITS)
  const numbers = useNumbers()
  const [problems, setProblems] = useState<Problem[]>([])
  const [opened, setOpened] = useState<MemberService>()
  const [asking, setAsking] = useState(false)
  const [saving, setSaving] = useState(false)

  const saved = edit?.opened ?? settings.data
  const draft = saved && { ...saved, ...edit?.changes }
  const members =
    kinds.data?.reduce((sum, { members: count }) => sum + count, 0) ?? 0
  const changed =
    inMenu.changed ||
    hasEdits(kindEdits) ||
    typedUrl.trim() !== '' ||
    JSON.stringify(draft) !== JSON.stringify(saved)

  const forget = (field: string) =>
    setProblems((now) => now.filter((one) => FIELDS[one] !== field))
  const change = (changes: Partial<Settings>, field?: string) => {
    if (!saved) return
    setEdit({ changes: { ...edit?.changes, ...changes }, opened: saved })
    if (field) forget(field)
  }

  const errorAt = (field: string) => {
    const problem = problems.find((one) => FIELDS[one] === field)
    return (
      problem &&
      {
        NO_WAY_TO_JOIN: text.signUp.missing,
        RESET_URL_FORMAT: text.urlFormat,
        RESET_URL_IN_USE: text.reset.inUse,
        RESET_URL_MISSING: text.reset.missing,
        RETURN_URL_FORMAT: text.urlFormat,
        RETURN_URL_IN_USE: text.returnUrls.inUse,
        RETURN_URL_MISSING: text.returnUrls.missing,
        RETURN_URL_TWICE: text.returnUrls.twice,
      }[problem]
    )
  }
  /** What is wrong with an address that someone has typed. */
  const wrongUrl = (url: string): Problem | undefined =>
    !isReturnUrl(url)
      ? 'RETURN_URL_FORMAT'
      : draft?.returnUrls.includes(url)
        ? 'RETURN_URL_TWICE'
        : undefined

  const refuse = (found: Problem[]) => {
    setProblems(found)
    if (found.length === 0) {
      // What it told to correct is correct now.
      dismissError()
      return false
    }
    showToast(
      found[0] === 'NO_WAY_TO_JOIN'
        ? text.signUp.missingNotice
        : text.checkFields,
      'error',
    )
    document.getElementById(FIELDS[found[0]])?.focus()
    return true
  }
  const addUrl = () => {
    const url = typedUrl.trim()
    const wrong = url ? wrongUrl(url) : undefined
    if (wrong) setProblems([...problems, wrong])
    if (!url || wrong) return document.getElementById(RETURN_URL)?.focus()
    change({ returnUrls: [...(draft?.returnUrls ?? []), url] }, RETURN_URL)
    setTypedUrl('')
  }

  /** With an address that someone has typed but not added. */
  const wanted = (): Settings | undefined => {
    if (!draft) return
    const url = typedUrl.trim()
    const resetUrl = draft.resetUrl.trim()
    const returnUrls = url ? [...draft.returnUrls, url] : draft.returnUrls
    const wrong = url ? wrongUrl(url) : undefined
    const noWay = !draft.passwordSignUp && draft.services.length === 0
    const found: Problem[] = [
      ...(noWay ? (['NO_WAY_TO_JOIN'] as const) : []),
      ...(resetUrl
        ? isPage(resetUrl)
          ? []
          : (['RESET_URL_FORMAT'] as const)
        : draft.passwordSignUp
          ? (['RESET_URL_MISSING'] as const)
          : services.data?.passwordMembers
            ? (['RESET_URL_IN_USE'] as const)
            : []),
      ...(wrong
        ? [wrong]
        : returnUrls.length > 0
          ? []
          : draft.services.length > 0
            ? (['RETURN_URL_MISSING'] as const)
            : services.data?.services.some((own) => own.members > 0)
              ? (['RETURN_URL_IN_USE'] as const)
              : []),
    ]
    return refuse(found) ? undefined : { ...draft, resetUrl, returnUrls }
  }

  /** Ways to join that are turned off, although members use them. */
  const turnedOff =
    saved && draft
      ? [
          ...(saved.passwordSignUp && !draft.passwordSignUp
            ? [
                {
                  count: services.data?.passwordMembers ?? 0,
                  isService: false,
                  name: text.password.name,
                },
              ]
            : []),
          ...saved.services
            .filter((service) => !draft.services.includes(service))
            .map((service) => ({
              count:
                services.data?.services.find((own) => own.service === service)
                  ?.members ?? 0,
              isService: true,
              name: names[service],
            })),
        ].filter(({ count }) => count > 0)
      : []

  const saveKinds = async () => {
    if (!kinds.data || !hasEdits(kindEdits)) return true
    try {
      const { kinds: after } = await request<{ kinds: KindSetting[] }>(
        '/kinds',
        'PUT',
        kindChanges(kinds.data, kindEdits),
        numbers.now,
      )
      numbers.next()
      client.setQueryData(kindsQuery.queryKey, after)
      setKindEdits(NO_EDITS)
      return true
    } catch (cause) {
      const refused = cause instanceof ContentRequestError && cause.status < 500
      const code = refused && cause.body.code
      const inUse = code === 'KIND_IN_USE'
      // It is in the list again, and so is what others have changed. If nobody knows whether
      // the server has saved it, new kinds would be there twice.
      if (refused) await kinds.refetch()
      else {
        await client.invalidateQueries({
          queryKey: kindsQuery.queryKey,
          refetchType: 'none',
        })
      }
      if (inUse) setKindEdits({ ...kindEdits, deleted: [] })
      const words = text.kinds
      // Someone else may have added some as well.
      const tooMany = code === 'TOO_MANY_KINDS'
      const problem = inUse ? words.inUse : tooMany ? words.most : words.refused
      showToast(refused ? problem : words.failed, 'error')
      return false
    }
  }
  const save = async () => {
    const next = wanted()
    setAsking(false)
    if (!saved || !next || saving) return
    setSaving(true)
    try {
      const { others, settings: after } = await saveSettings<Settings>(
        '/api/members/settings',
        saved,
        next,
      )
      client.setQueryData(settingsQuery.queryKey, after)
      // What someone changed in the meantime is not saved yet.
      setEdit((now) => (now === edit ? null : now))
      setTypedUrl('')
      if (await saveKinds()) {
        const menuMoved = await inMenu.save()
        showToast(savedNotice(locale, others || menuMoved))
      }
      void client.invalidateQueries({ queryKey: memberListKey })
    } catch (cause) {
      const code = cause instanceof SettingsError ? cause.code : undefined
      if (code && code in FIELDS) refuse([code as Problem])
      else {
        showToast(text.services.failed, 'error')
        // Someone may have joined, or taken the keys away.
        void kinds.refetch()
        void services.refetch()
      }
    }
    setSaving(false)
  }
  const ask = () => {
    if (turnedOff.length === 0) return void save()
    if (wanted()) setAsking(true)
  }

  const lost = (services.data?.services ?? []).filter(
    ({ needsSecret, service }) =>
      needsSecret && draft?.services.includes(service),
  )
  const signUpError = errorAt(SIGN_UP)
  const resetError = errorAt(RESET_URL)

  return (
    <SettingsBody
      changed={changed}
      failed={Boolean(
        (settings.error && !settings.data) ||
        (services.error && !services.data) ||
        (kinds.error && !kinds.data) ||
        inMenu.error,
      )}
      inMenu
      onRetry={() => {
        void settings.refetch()
        void services.refetch()
        void kinds.refetch()
        void inMenu.refetch()
      }}
      onSave={ask}
      ready={Boolean(draft && services.data && kinds.data)}
      saving={saving}
      title={text.title}
    >
      {draft && services.data && kinds.data && (
        <>
          {lost.length > 0 && (
            <Alert
              description={[
                text.lost.text,
                services.data.passwordMembers > 0 && text.lost.others,
              ]
                .filter(Boolean)
                .join(' ')}
              title={text.lost.title(lost.map(({ service }) => names[service]))}
              tone="error"
            />
          )}
          {(mail === 'notSetUp' || mail === 'needsPassword') && (
            <Alert
              description={text.begin.text}
              title={text.begin.title}
              tone="warning"
            />
          )}
          <MenuCard inMenu={inMenu} />
          <Card description={text.signUp.help} title={text.signUp.title}>
            <InfoTable>
              <FormRow
                group="switch"
                help={text.password.help}
                id="password-sign-up"
                label={text.password.label}
                tight
              >
                <Box id={SIGN_UP} outline="none" tabIndex={-1}>
                  <Switch
                    checked={draft.passwordSignUp}
                    label={text.password.label}
                    onChange={(passwordSignUp) => {
                      change({ passwordSignUp }, SIGN_UP)
                      if (!passwordSignUp && !draft.resetUrl) forget(RESET_URL)
                    }}
                  >
                    {draft.passwordSignUp ? text.on : text.off}
                  </Switch>
                </Box>
              </FormRow>
              <FormRow
                group="radios"
                help={
                  members > 0
                    ? text.usernames.locked(members)
                    : text.usernames.begin
                }
                id="usernames"
                label={text.usernames.label}
              >
                <RadioGroup
                  describedBy={rowHelp('usernames')}
                  disabled={members > 0}
                  label={text.usernames.label}
                  name="usernames"
                  onChange={(usernames) => change({ usernames })}
                  options={(['chosen', 'email'] as const).map((value) => ({
                    label: text.usernames[value],
                    value,
                  }))}
                  value={draft.usernames}
                />
              </FormRow>
              <FormRow
                help={text.reset.help}
                id={RESET_URL}
                label={text.reset.label}
              >
                <Box maxW="480px" w="100%">
                  <TextInput
                    aria-describedby={[
                      rowHelp(RESET_URL),
                      resetError && `${RESET_URL}-error`,
                    ]
                      .filter(Boolean)
                      .join(' ')}
                    autoCapitalize="none"
                    autoComplete="off"
                    id={RESET_URL}
                    inputMode="url"
                    invalid={Boolean(resetError)}
                    onChange={({ currentTarget }) =>
                      change({ resetUrl: currentTarget.value }, RESET_URL)
                    }
                    placeholder="https://"
                    value={draft.resetUrl}
                  />
                </Box>
                {resetError && (
                  <FieldError id={RESET_URL}>{resetError}</FieldError>
                )}
              </FormRow>
            </InfoTable>
            {signUpError && <FieldError id={SIGN_UP}>{signUpError}</FieldError>}
          </Card>
          <ServicesCard
            names={names}
            on={draft.services}
            onOpen={setOpened}
            onSwitch={(service, on) => {
              const rest = draft.services.filter((one) => one !== service)
              change({ services: on ? [...rest, service] : rest }, SIGN_UP)
            }}
            services={services.data.services}
            text={text}
          />
          <ReturnUrlsCard
            error={errorAt(RETURN_URL)}
            onAdd={addUrl}
            onRemove={(url) =>
              change({
                returnUrls: draft.returnUrls.filter((one) => one !== url),
              })
            }
            onType={(value) => {
              forget(RETURN_URL)
              setTypedUrl(value)
            }}
            text={text}
            typed={typedUrl}
            urls={draft.returnUrls}
          />
          <KindsCard
            edits={kindEdits}
            kinds={kinds.data}
            onChange={setKindEdits}
            text={text}
          />
          <Card description={text.list.help} title={text.list.title}>
            <InfoTable>
              <FormRow
                group="switch"
                help={text.list.mask.help}
                id="mask-list"
                label={text.list.mask.label}
                tight
              >
                <Switch
                  checked={draft.maskList}
                  label={text.list.mask.label}
                  onChange={(maskList) => change({ maskList })}
                >
                  {draft.maskList ? text.on : text.off}
                </Switch>
              </FormRow>
            </InfoTable>
          </Card>
          {opened && (
            <ServiceDialog
              list={services.data}
              name={names[opened.service]}
              onClose={() => setOpened(undefined)}
              onSaved={(list) =>
                client.setQueryData(servicesQuery.queryKey, list)
              }
              own={opened}
              text={text}
            />
          )}
          {asking && (
            <Question
              cancel={text.cancel}
              confirm={text.turnOff.confirm}
              onClose={() => setAsking(false)}
              onConfirm={() => void save()}
              title={text.turnOff.title(turnedOff.map(({ name }) => name))}
            >
              <VStack gap="8px">
                {turnedOff.map(({ count, isService, name }) => (
                  <Text
                    key={name}
                    color="$text"
                    typography="body"
                    wordBreak="keep-all"
                  >
                    {text.turnOff.text(name, count, isService)}
                  </Text>
                ))}
              </VStack>
            </Question>
          )}
        </>
      )}
    </SettingsBody>
  )
}
