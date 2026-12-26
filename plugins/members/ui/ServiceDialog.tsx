'use client'

import { Box, Flex, Grid, Input, Text, VStack } from '@devup-ui/react'
import { CheckCircleIcon } from '@phosphor-icons/react/dist/ssr/CheckCircle'
import { CopyIcon } from '@phosphor-icons/react/dist/ssr/Copy'
import { FileIcon } from '@phosphor-icons/react/dist/ssr/File'
import { useQuery } from '@tanstack/react-query'
import { type ReactNode, useRef, useState } from 'react'

import { Button } from '@/components/common/Button'
import { FieldError } from '@/components/common/Field'
import { IconButton } from '@/components/common/IconButton'
import {
  Modal,
  ModalActions,
  ModalBody,
  useCloseModal,
} from '@/components/common/Modal'
import { TextField, TextInput } from '@/components/common/TextField'
import { copyText } from '@/lib/clipboard'
import { ContentRequestError } from '@/lib/content'
import { goneAccount } from '@/lib/content-edit'
import { timeAt } from '@/lib/days'
import { useLocale } from '@/lib/locale'
import { siteQuery } from '@/lib/site'
import { showToast } from '@/lib/toast'

import { request } from './api'
import type { MemberService, ServiceList } from './settings-api'
import type { SettingsText } from './settings-text'

type Field = 'clientId' | 'keyId' | 'origin' | 'secret' | 'teamId'
type Errors = Partial<Record<Field, string>>

const FIELDS: Field[] = ['clientId', 'teamId', 'keyId', 'secret', 'origin']
const idOf = (field: Field) => `service-${field}`

/** The service sends people back over the internet. Only this computer needs no lock. */
const isSafe = (origin: string) =>
  origin.startsWith('https://') ||
  /^http:\/\/(localhost|127\.0\.0\.1)(:|$)/.test(origin)

/** Enters what a service has given for the site. Figma: 54:29926 and 292:145580. */
export function ServiceDialog({
  list,
  name,
  onClose,
  own,
  ...form
}: {
  list: ServiceList
  /** Of the service. */
  name: string
  onClose: () => void
  onSaved: (list: ServiceList) => void
  own: MemberService
  text: SettingsText
}) {
  return (
    <Modal onClose={onClose} pairs title={form.text.services.settingsOf(name)}>
      <Form {...form} list={list} name={name} onClose={onClose} own={own} />
    </Modal>
  )
}

function Form({
  list: { callbackPath, people },
  name,
  onClose,
  onSaved,
  own,
  text,
}: Parameters<typeof ServiceDialog>[0]) {
  const locale = useLocale()
  const words = text.services
  const { apple } = text
  const service = text.service[own.service]
  const isApple = own.service === 'apple'
  const close = useCloseModal()
  const timeZone = useQuery(siteQuery).data?.timeZone ?? 'Asia/Seoul'
  const file = useRef<HTMLInputElement>(null)
  const [values, setValues] = useState({
    clientId: own.clientId ?? '',
    keyId: own.keyId ?? '',
    teamId: own.teamId ?? '',
  })
  const [secret, setSecret] = useState('')
  const [fileName, setFileName] = useState('')
  const hasSecret = own.clientId !== null && !own.needsSecret
  /** Whether someone enters another secret than the one that is stored. */
  const [renewing, setRenewing] = useState(!hasSecret)
  const [errors, setErrors] = useState<Errors>(
    own.needsSecret ? { secret: words.secretLost } : {},
  )
  const [busy, setBusy] = useState(false)

  const { origin } = window.location
  const callback = `${origin}${callbackPath}${own.service}`

  const refuse = (found: Errors) => {
    setErrors(found)
    const first = FIELDS.find((field) => found[field])
    if (first) document.getElementById(idOf(first))?.focus()
  }
  const change = (field: Field) => () =>
    setErrors((now) => ({ ...now, [field]: undefined }))

  const save = async () => {
    if (busy) return
    const { clientId, keyId, teamId } = values
    const labels = {
      clientId: service.clientId.label,
      keyId: apple.keyId.label,
      teamId: apple.teamId.label,
    }
    const found: Errors = {
      ...(!clientId.trim() && { clientId: text.missing(labels.clientId) }),
      ...(isApple && !teamId.trim() && { teamId: text.missing(labels.teamId) }),
      ...(isApple && !keyId.trim() && { keyId: text.missing(labels.keyId) }),
      ...(renewing &&
        !secret.trim() && {
          secret: isApple
            ? apple.fileMissing
            : own.needsSecret
              ? words.secretLost
              : words.secretMissing,
        }),
      ...(!isSafe(origin) && { origin: words.callbackInsecure }),
    }
    if (Object.keys(found).length > 0) return refuse(found)
    setBusy(true)
    try {
      onSaved(
        await request<ServiceList>(`/services/${own.service}`, 'PUT', {
          clientId,
          origin,
          ...(isApple && { keyId, teamId }),
          ...(renewing && { secret }),
        }),
      )
      onClose()
      showToast(words.savedOf(name))
    } catch (cause) {
      const problems =
        cause instanceof ContentRequestError
          ? (cause.body.problems as Partial<Record<Field, string>> | undefined)
          : undefined
      if (problems) {
        const told = Object.entries(problems).map(([field, problem]) => [
          field,
          field === 'secret'
            ? problem === 'missing'
              ? words.secretMissing
              : isApple
                ? apple.fileFormat
                : words.secretFormat
            : field === 'origin'
              ? words.callbackInsecure
              : problem === 'missing'
                ? text.missing(labels[field as keyof typeof labels])
                : problem === 'tooLong'
                  ? words.tooLong
                  : field === 'clientId'
                    ? words.wrongId
                    : apple.idFormat,
        ])
        refuse(Object.fromEntries(told) as Errors)
      } else {
        showToast(words.failed, 'error')
      }
      setBusy(false)
    }
  }

  const input = (
    field: 'clientId' | 'keyId' | 'teamId',
    { help, label }: { help: string; label: string },
  ) => (
    <TextField
      autoCapitalize="none"
      autoComplete="off"
      error={errors[field]}
      help={help}
      id={idOf(field)}
      label={label}
      onChange={({ currentTarget }) => {
        const { value } = currentTarget
        change(field)()
        setValues((now) => ({ ...now, [field]: value }))
      }}
      placeholder={
        field === 'clientId' && !isApple ? words.columns.clientId : undefined
      }
      spellCheck={false}
      value={values[field]}
    />
  )
  const saved = own.savedAt && (
    <Flex alignItems="center" flex="1" gap="6px" minW="0">
      <Flex color="$success" flexShrink={0}>
        <CheckCircleIcon aria-hidden="true" size={16} />
      </Flex>
      <Text color="$text" overflowWrap="anywhere" typography="body">
        {words.savedBy(
          timeAt(own.savedAt, timeZone).slice(0, 10),
          own.savedBy
            ? (people[own.savedBy] ?? own.savedBy)
            : goneAccount(locale),
        )}
      </Text>
    </Flex>
  )

  return (
    <>
      <ModalBody>
        <Box
          as="form"
          id="service-form"
          noValidate
          onSubmit={(event) => {
            event.preventDefault()
            void save()
          }}
        >
          <VStack gap="20px">
            {input('clientId', service.clientId)}
            {isApple && (
              <Grid
                gap={['20px', '12px']}
                gridTemplateColumns={['1fr', '1fr 1fr']}
              >
                {input('teamId', apple.teamId)}
                {input('keyId', apple.keyId)}
              </Grid>
            )}
            {isApple ? (
              <Named
                error={errors.secret}
                help={apple.fileHelp}
                id={idOf('secret')}
                label={service.secret.label}
              >
                <Input
                  ref={file}
                  accept=".p8"
                  aria-label={service.secret.label}
                  display="none"
                  onChange={({ currentTarget }) => {
                    const [chosen] = currentTarget.files ?? []
                    currentTarget.value = ''
                    if (!chosen) return
                    void chosen.text().then((content) => {
                      change('secret')()
                      setFileName(chosen.name)
                      setSecret(content)
                      setRenewing(true)
                    })
                  }}
                  type="file"
                />
                <Flex alignItems="center" gap="12px">
                  {fileName ? (
                    <Flex alignItems="center" flex="1" gap="6px" minW="0">
                      <Flex color="$caption" flexShrink={0}>
                        <FileIcon aria-hidden="true" size={16} />
                      </Flex>
                      <Text
                        color="$text"
                        overflowWrap="anywhere"
                        typography="body"
                      >
                        {fileName}
                      </Text>
                    </Flex>
                  ) : (
                    (hasSecret && saved) || (
                      <Text color="$caption" flex="1" typography="body">
                        {apple.noFile}
                      </Text>
                    )
                  )}
                  <Button
                    aria-describedby={
                      errors.secret && `${idOf('secret')}-error`
                    }
                    id={idOf('secret')}
                    onClick={() => file.current?.click()}
                    size="sm"
                    variant="secondary"
                  >
                    {hasSecret || fileName ? apple.chooseNew : apple.choose}
                  </Button>
                </Flex>
              </Named>
            ) : renewing ? (
              <TextField
                autoComplete="off"
                error={errors.secret}
                help={
                  own.clientId === null ? words.secretHelp : words.secretKept
                }
                id={idOf('secret')}
                label={service.secret.label}
                onChange={({ currentTarget }) => {
                  change('secret')()
                  setSecret(currentTarget.value)
                }}
                placeholder={
                  own.clientId === null
                    ? words.secretPlaceholder
                    : words.secretNew
                }
                spellCheck={false}
                value={secret}
              />
            ) : (
              <Named
                help={words.secretKept}
                id={idOf('secret')}
                label={service.secret.label}
              >
                <Flex alignItems="center" gap="12px">
                  {saved}
                  <Button
                    id={idOf('secret')}
                    onClick={() => {
                      setRenewing(true)
                      requestAnimationFrame(() =>
                        document.getElementById(idOf('secret'))?.focus(),
                      )
                    }}
                    size="sm"
                    variant="secondary"
                  >
                    {words.newSecret}
                  </Button>
                </Flex>
              </Named>
            )}
            <Named
              error={errors.origin}
              help={service.callback}
              id={idOf('origin')}
              label={words.callback}
              note={
                own.callback && own.callback !== callback
                  ? words.callbackChanges(own.callback)
                  : undefined
              }
            >
              <Flex alignItems="center" gap="12px">
                <Box flex="1" minW="0">
                  <TextInput
                    aria-label={words.callback}
                    id={idOf('origin')}
                    readOnly
                    value={callback}
                  />
                </Box>
                <IconButton
                  aria-label={words.copy}
                  onClick={() =>
                    void copyText(callback, words.copied, words.copyFailed)
                  }
                  outlined
                >
                  <CopyIcon aria-hidden="true" size={20} />
                </IconButton>
              </Flex>
            </Named>
            <Named
              help={service.received}
              id="service-received"
              label={words.received}
            >
              <Text color="$text" typography="body">
                {service.receivedItems}
              </Text>
            </Named>
          </VStack>
        </Box>
      </ModalBody>
      <ModalActions>
        <Button onClick={close} variant="secondary">
          {text.cancel}
        </Button>
        <Button
          aria-busy={busy}
          disabled={busy}
          form="service-form"
          type="submit"
        >
          {words.save}
        </Button>
      </ModalActions>
    </>
  )
}

/** Something with a name and a help text that is no field itself. */
function Named({
  children,
  error,
  help,
  id,
  label,
  note,
}: {
  children: ReactNode
  error?: string
  help: string
  id: string
  label: string
  note?: string
}) {
  return (
    <VStack gap="8px">
      <VStack>
        <Text color="$title" typography="body600" wordBreak="keep-all">
          {label}
        </Text>
        <Text color="$caption" typography="caption" wordBreak="keep-all">
          {help}
        </Text>
      </VStack>
      {children}
      {note && (
        <Text color="$warning" overflowWrap="anywhere" typography="caption">
          {note}
        </Text>
      )}
      {error && <FieldError id={id}>{error}</FieldError>}
    </VStack>
  )
}
