'use client'

import { Box } from '@devup-ui/react'
import { useQuery, useQueryClient } from '@tanstack/react-query'
import { useSearchParams } from 'next/navigation'
import { type ComponentProps, useState } from 'react'

import { Alert } from '@/components/common/Alert'
import { Button } from '@/components/common/Button'
import { Card } from '@/components/common/Card'
import { FieldError } from '@/components/common/Field'
import { FormRow, rowHelp } from '@/components/common/FormRow'
import { InfoTable } from '@/components/common/InfoTable'
import { PasswordField } from '@/components/common/PasswordField'
import { SelectField } from '@/components/common/SelectField'
import { TextInput } from '@/components/common/TextField'
import { MenuCard } from '@/components/settings/MenuCard'
import { pluginText } from '@/components/settings/plugin-text'
import { savedNotice } from '@/components/settings/saved-notice'
import { SettingsBody } from '@/components/settings/SettingsBody'
import { useInMenu } from '@/components/settings/use-in-menu'
import { useLocale } from '@/lib/locale'
import { saveSettings, SettingsError } from '@/lib/settings'
import { dismissError, showToast } from '@/lib/toast'

import {
  MAIL_PATH,
  mailKey,
  type MailServer,
  mailServerQuery,
  type MailValues,
  type Security,
} from './api'
import {
  draftOf,
  FIELDS,
  isLost,
  type MailDraft,
  MISSING,
  passwordState,
  PORTS,
  type Problem,
  problemsOf,
  valuesOf,
  wantedOf,
} from './mail-draft'
import { settingsText } from './settings-text'
import { TestMail } from './TestMail'

const SECURITIES: Security[] = ['startTls', 'tls', 'none']
/** What the server finds that the page did not. */
const REFUSALS: Record<string, Problem> = {
  INVALID_ADMIN_URL: 'ADMIN_FORMAT',
  INVALID_FROM_ADDRESS: 'ADDRESS_FORMAT',
  INVALID_HOST: 'HOST_MISSING',
  INVALID_PORT: 'PORT',
  INVALID_REPLY_TO: 'REPLY_FORMAT',
}

/** A row with one line of text. */
function TextRow({
  error,
  help,
  id,
  label,
  ...input
}: ComponentProps<typeof TextInput> & {
  error?: string
  help?: string
  id: string
  label: string
}) {
  const described = [help && rowHelp(id), error && `${id}-error`]
  return (
    <FormRow help={help} id={id} label={label} roomy>
      <Box maxW="480px" w="100%">
        <TextInput
          {...input}
          aria-describedby={described.filter(Boolean).join(' ') || undefined}
          autoComplete="off"
          id={id}
          invalid={Boolean(error)}
        />
      </Box>
      {error && <FieldError id={id}>{error}</FieldError>}
    </FormRow>
  )
}

/** The server that sends the mails, and who they are from. Figma: EN-14 (280:118805). */
export function MailSettings() {
  const locale = useLocale()
  const text = settingsText(locale)
  const client = useQueryClient()
  const inMenu = useInMenu('mail')
  const fromMails = useSearchParams().get('from') === 'mail'
  const { data, error, refetch } = useQuery(mailServerQuery)
  /** The settings that the changes were made to, whatever others save since. */
  const [edit, setEdit] = useState<{
    changes: Partial<MailDraft>
    opened: MailServer
  } | null>(null)
  const [problems, setProblems] = useState<Problem[]>([])
  const [saving, setSaving] = useState(false)
  const [testing, setTesting] = useState(false)

  const opened = edit?.opened ?? data
  const saved = opened && draftOf(opened, window.location.origin)
  const draft = saved && { ...saved, ...edit?.changes }
  const changed =
    inMenu.changed || JSON.stringify(draft) !== JSON.stringify(saved)

  const change = (changes: Partial<MailDraft>, ...fields: string[]) => {
    if (!opened) return
    setEdit({ changes: { ...edit?.changes, ...changes }, opened })
    setProblems(problems.filter((one) => !fields.includes(FIELDS[one])))
  }
  const errorAt = (id: string) => {
    const problem = problems.find((one) => FIELDS[one] === id)
    return problem && text.errors[problem]
  }
  const refuse = (found: Problem[]) => {
    setProblems(found)
    if (found.length === 0) {
      // What it told to correct is correct now.
      dismissError()
      return false
    }
    showToast(pluginText(locale).check(found.length), 'error')
    document.getElementById(FIELDS[found[0]])?.focus()
    return true
  }

  const save = async () => {
    if (!opened || !draft || saving || refuse(problemsOf(opened, draft))) return
    setSaving(true)
    try {
      let answer: MailServer | undefined
      const { others } = await saveSettings<MailValues>(
        '/api/mail/settings',
        valuesOf(opened),
        wantedOf(draft),
        (server) => {
          answer = server as MailServer
          return valuesOf(answer)
        },
      )
      client.setQueryData(mailServerQuery.queryKey, answer)
      // What someone changed in the meantime is not saved yet.
      setEdit((now) => (now === edit ? null : now))
      const menuMoved = await inMenu.save()
      void client.invalidateQueries({
        predicate: ({ queryKey }) =>
          queryKey[0] === mailKey[0] && queryKey[1] !== 'settings',
      })
      showToast(savedNotice(locale, others || menuMoved))
    } catch (cause) {
      const code = cause instanceof SettingsError && cause.code
      const now = passwordState(opened, draft)
      const problem =
        code === 'PASSWORD_REQUIRED'
          ? // Someone else may have changed the server in the meantime.
            MISSING[now === 'kept' ? 'again' : now]
          : code && REFUSALS[code]
      if (problem) refuse([problem])
      else showToast(text.saveFailed, 'error')
    }
    setSaving(false)
  }

  const rowOf = (
    name: 'adminUrl' | 'fromAddress' | 'fromName' | 'host' | 'port' | 'replyTo',
    id: string,
    example?: string,
  ) => ({
    error: errorAt(id),
    help: undefined as string | undefined,
    ...text.fields[name],
    id,
    onChange: ({ currentTarget }: { currentTarget: HTMLInputElement }) =>
      change(
        { [name]: currentTarget.value },
        id,
        // Another server needs the password again, the one from before does not.
        ...(name === 'host' ? [FIELDS.PASSWORD_AGAIN] : []),
      ),
    placeholder: example && text.example(example),
    value: draft?.[name] ?? '',
  })
  const state = opened && draft && passwordState(opened, draft)
  const { password } = text.fields
  // It shows at once, not only after someone has tried to save.
  const passwordError =
    errorAt(FIELDS.PASSWORD_AGAIN) ??
    (state === 'lost' && !draft?.password
      ? text.errors.PASSWORD_LOST
      : undefined)

  return (
    <SettingsBody
      action={
        <Button
          disabled={!draft}
          onClick={() => {
            if (opened && draft && !refuse(problemsOf(opened, draft))) {
              setTesting(true)
            }
          }}
          variant="secondary"
        >
          {text.test.title}
        </Button>
      }
      actionBelow
      back={fromMails ? { href: MAIL_PATH, label: text.back } : undefined}
      changed={changed}
      failed={Boolean((error && !data) || inMenu.error)}
      onRetry={() => {
        void refetch()
        void inMenu.refetch()
      }}
      onSave={() => void save()}
      ready={Boolean(draft)}
      saving={saving}
      title={text.title}
    >
      {opened && draft && (
        <>
          {!opened.isSetUp && (
            <Alert
              description={text.notSetUp.text}
              title={text.notSetUp.title}
              tone="warning"
            />
          )}
          {isLost(opened) && (
            <Alert
              description={text.lost.text}
              title={text.lost.title}
              tone="error"
            />
          )}
          <MenuCard inMenu={inMenu} />
          <Card title={text.sender}>
            <InfoTable>
              <TextRow {...rowOf('fromName', 'mail-from-name')} />
              <TextRow
                {...rowOf(
                  'fromAddress',
                  FIELDS.ADDRESS_FORMAT,
                  'no-reply@example.com',
                )}
                inputMode="email"
              />
              <TextRow
                {...rowOf('replyTo', FIELDS.REPLY_FORMAT, 'info@example.com')}
                inputMode="email"
              />
              <TextRow
                {...rowOf(
                  'adminUrl',
                  FIELDS.ADMIN_FORMAT,
                  'https://admin.example.com',
                )}
                help={
                  opened.isSetUp
                    ? text.fields.adminUrl.help
                    : `${text.fields.adminUrl.help} ${text.fields.adminUrl.filled}`
                }
                inputMode="url"
              />
            </InfoTable>
          </Card>
          <Card description={text.serverHelp} title={text.server}>
            <InfoTable>
              <TextRow
                {...rowOf('host', FIELDS.HOST_MISSING, 'smtp.example.com')}
              />
              <FormRow
                help={text.fields.security.help}
                id="mail-security"
                label={text.fields.security.label}
              >
                <Box w={['100%', '280px']}>
                  <SelectField
                    hideLabel
                    id="mail-security"
                    label={text.fields.security.label}
                    onChange={(value) => {
                      const security = value as Security
                      // A port that someone chose stays.
                      const usual = draft.port.trim() === PORTS[draft.security]
                      change(
                        { security, ...(usual && { port: PORTS[security] }) },
                        ...(usual ? [FIELDS.PORT] : []),
                      )
                    }}
                    options={SECURITIES.map((value) => ({
                      label: text.security[value],
                      value,
                    }))}
                    value={draft.security}
                  />
                </Box>
                {draft.security === 'none' && (
                  <Alert
                    description={text.open.text}
                    title={
                      draft.username.trim()
                        ? text.open.withPassword
                        : text.open.title
                    }
                    tone="warning"
                  />
                )}
              </FormRow>
              <TextRow {...rowOf('port', FIELDS.PORT)} inputMode="numeric" />
              <TextRow
                {...text.fields.username}
                id="mail-username"
                onChange={({ currentTarget }) =>
                  change(
                    { username: currentTarget.value },
                    FIELDS.PASSWORD_AGAIN,
                  )
                }
                value={draft.username}
              />
              <FormRow
                help={state === 'kept' ? password.keptHelp : password.newHelp}
                id={FIELDS.PASSWORD_AGAIN}
                label={password.label}
              >
                <Box maxW="480px" w="100%">
                  <PasswordField
                    autoComplete="new-password"
                    error={passwordError}
                    hideLabel
                    id={FIELDS.PASSWORD_AGAIN}
                    label={password.label}
                    onChange={({ currentTarget }) =>
                      change(
                        { password: currentTarget.value },
                        FIELDS.PASSWORD_AGAIN,
                      )
                    }
                    placeholder={
                      state === 'kept'
                        ? password.kept
                        : state === 'again'
                          ? password.ofNewServer
                          : state === 'lost'
                            ? text.lost.placeholder
                            : undefined
                    }
                    value={draft.password}
                  />
                </Box>
                {state === 'again' && !draft.password && !passwordError && (
                  <Alert
                    description={text.again.text}
                    title={text.again.title}
                    tone="warning"
                  />
                )}
              </FormRow>
            </InfoTable>
          </Card>
        </>
      )}
      {testing && draft && (
        <TestMail
          body={{ settings: wantedOf(draft) }}
          onClose={() => setTesting(false)}
        />
      )}
    </SettingsBody>
  )
}
