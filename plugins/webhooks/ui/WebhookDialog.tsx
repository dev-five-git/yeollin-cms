'use client'

import { Box, Flex, Text, VStack } from '@devup-ui/react'
import { ArrowCounterClockwiseIcon } from '@phosphor-icons/react/dist/ssr/ArrowCounterClockwise'
import { useQuery } from '@tanstack/react-query'
import { type FormEvent, useState } from 'react'

import { Alert } from '@/components/common/Alert'
import { Button } from '@/components/common/Button'
import { Field, FieldError } from '@/components/common/Field'
import { LabeledCheckbox } from '@/components/common/LabeledCheckbox'
import {
  Modal,
  ModalActions,
  ModalBody,
  ModalForm,
  useCloseModal,
} from '@/components/common/Modal'
import { Skeleton } from '@/components/common/Skeleton'
import { TextField, TextInput } from '@/components/common/TextField'
import { useLocale } from '@/lib/locale'
import { changedFields, useMakeOnce } from '@/lib/make-once'
import { showToast } from '@/lib/toast'

import {
  changeWebhook,
  createWebhook,
  type Webhook,
  type WebhookDraft,
  WebhookError,
  webhookKey,
  webhookQuery,
} from './api'
import { SecretField } from './SecretField'
import {
  changesOf,
  FIELDS,
  NEW_WEBHOOK,
  type Problem,
  problemsOf,
} from './webhook-draft'
import { chosenOf, EVENTS } from './webhook-events'
import type { WebhooksText } from './webhooks-text'

interface Props {
  onGone: () => void
  onSaved: (webhook: Webhook) => void
  text: WebhooksText
  /** Whether it is to be turned on, for which it still needs an event. */
  turningOn?: boolean
  /** Left out for a new one. */
  webhook?: Webhook
}

/** Figma: 10:41069, 238:69091, and 238:69460. */
export function WebhookDialog({
  onClose,
  ...form
}: Props & { onClose: () => void }) {
  const { text, webhook } = form
  return (
    <Modal
      onClose={onClose}
      pairs
      title={webhook ? text.dialog.edit : text.add}
    >
      <WebhookForm {...form} />
    </Modal>
  )
}

function WebhookForm({
  onGone,
  onSaved,
  text,
  turningOn = false,
  webhook,
}: Props) {
  const locale = useLocale()
  const words = text.dialog
  const close = useCloseModal()
  // The address goes away together with the dialog.
  const {
    data: before,
    isFetching,
    refetch,
  } = useQuery(webhookQuery(webhook?.id, onGone))
  const [typed, setTyped] = useState<Partial<WebhookDraft>>(
    turningOn ? { enabled: true } : {},
  )
  /** What the fields have before someone writes into them. */
  const begun: WebhookDraft = {
    ...NEW_WEBHOOK,
    ...(webhook && {
      enabled: webhook.enabled,
      eventNames: webhook.eventNames,
      name: webhook.name,
    }),
    ...before,
    ...(turningOn && { enabled: true }),
  }
  const draft = { ...begun, ...typed }
  const [problems, setProblems] = useState<Problem[]>(
    turningOn ? ['EVENTS_REQUIRED'] : [],
  )
  const [pending, setPending] = useState(false)
  const once = useMakeOnce<WebhookDraft>(webhookKey)
  const waiting = webhook !== undefined && !before

  const change = (changes: Partial<WebhookDraft>, ...solved: Problem[]) => {
    setTyped({ ...typed, ...changes })
    setProblems(problems.filter((problem) => !solved.includes(problem)))
  }
  const errorAt = (id: string) => {
    const problem = problems.find((one) => FIELDS[one] === id)
    return problem && text.errors[problem]
  }
  const refuse = (found: Problem[]) => {
    setProblems(found)
    document.getElementById(FIELDS[found[0]])?.focus()
  }

  const submit = async (event: FormEvent) => {
    event.preventDefault()
    if (pending || waiting) return
    const wanted = {
      ...draft,
      name: draft.name.trim(),
      url: draft.url.trim(),
    }
    // Turned on, it has to send something that this application has.
    const events = turningOn
      ? chosenOf(wanted.eventNames).map(({ name }) => name)
      : wanted.eventNames
    const found = problemsOf(wanted, {
      events,
      isNew: !webhook || webhook.needsSecret,
      needsEvents: draft.enabled || typed.eventNames !== undefined,
    })
    if (found.length > 0) return refuse(found)

    setProblems([])
    setPending(true)
    try {
      onSaved(
        webhook && before
          ? await changeWebhook(webhook.id, changesOf(before, wanted))
          : await once.make(wanted, {
              changed: changedFields,
              create: createWebhook,
              goOn: changeWebhook,
            }),
      )
    } catch (cause) {
      setPending(false)
      const { code, status } =
        cause instanceof WebhookError ? cause : new WebhookError(0)
      if (status === 404) onGone()
      else if (code in FIELDS) refuse([code as Problem])
      else showToast(text.saveFailed, 'error')
    }
  }

  const eventsError = errorAt(FIELDS.EVENTS_REQUIRED)
  const timeoutError = errorAt(FIELDS.TIMEOUT_INVALID)
  const notes = EVENTS.flatMap(({ note }) => (note ? [note[locale]] : []))

  return (
    <ModalForm
      changed={Object.keys(changedFields(begun, draft)).length > 0}
      onSubmit={submit}
    >
      <ModalBody>
        {webhook?.needsSecret && (
          <Alert
            description={words.secretLost.text}
            title={words.secretLost.title}
            tone="error"
          />
        )}
        <TextField
          autoComplete="off"
          error={errorAt(FIELDS.NAME_INVALID)}
          id={FIELDS.NAME_INVALID}
          label={words.name}
          maxLength={100}
          onChange={({ currentTarget }) =>
            change({ name: currentTarget.value }, 'NAME_INVALID', 'NAME_TAKEN')
          }
          value={draft.name}
        />
        {waiting ? (
          <Field
            error={isFetching ? undefined : words.addressFailed}
            id={FIELDS.ADDRESS_INVALID}
            label={words.address}
          >
            <Box aria-busy={isFetching} h={['48px', '40px']}>
              <Skeleton height="100%" width="100%" />
            </Box>
          </Field>
        ) : (
          <TextField
            autoCapitalize="none"
            autoComplete="off"
            error={errorAt(FIELDS.ADDRESS_INVALID)}
            id={FIELDS.ADDRESS_INVALID}
            inputMode="url"
            label={words.address}
            onChange={({ currentTarget }) =>
              change(
                { url: currentTarget.value },
                'ADDRESS_HAS_EXTRAS',
                'ADDRESS_INVALID',
                'PRIVATE_ADDRESS',
              )
            }
            spellCheck={false}
            value={draft.url}
          />
        )}
        {waiting && !isFetching && (
          <Flex mt="-8px">
            <Button
              icon={
                <Flex color="$caption">
                  <ArrowCounterClockwiseIcon aria-hidden="true" size={16} />
                </Flex>
              }
              onClick={() => void refetch()}
              size="sm"
              variant="secondary"
            >
              {words.retry}
            </Button>
          </Flex>
        )}
        <SecretField
          error={errorAt(FIELDS.SECRET_INVALID)}
          onChange={(secret) => change({ secret }, 'SECRET_INVALID')}
          placeholder={
            webhook?.needsSecret
              ? words.secretLost.placeholder
              : webhook && words.secretKept
          }
          text={text}
          value={draft.secret}
        />
        <VStack
          aria-describedby={
            eventsError ? `${FIELDS.EVENTS_REQUIRED}-error` : undefined
          }
          aria-labelledby={`${FIELDS.EVENTS_REQUIRED}-label`}
          as="fieldset"
          border="none"
          gap="10px"
          id={FIELDS.EVENTS_REQUIRED}
          m="0"
          minW="0"
          outline="none"
          p="0"
          tabIndex={-1}
        >
          <Text
            color="$title"
            id={`${FIELDS.EVENTS_REQUIRED}-label`}
            typography="body600"
          >
            {words.events}
          </Text>
          <Box
            columnGap="12px"
            display="grid"
            gridTemplateColumns={['1fr', 'repeat(2, 1fr)']}
            rowGap={['0', '12px']}
          >
            {EVENTS.map(({ name, when }) => (
              <Flex key={name} alignItems="center" minH={['44px', '0']}>
                <LabeledCheckbox
                  checked={draft.eventNames.includes(name)}
                  onChange={(chosen) =>
                    change(
                      {
                        // Those of plugins that are left out stay as they are.
                        eventNames: chosen
                          ? [...draft.eventNames, name]
                          : draft.eventNames.filter((one) => one !== name),
                      },
                      'EVENTS_REQUIRED',
                    )
                  }
                >
                  {when[locale]}
                </LabeledCheckbox>
              </Flex>
            ))}
          </Box>
          {notes.map((note) => (
            <Text
              key={note}
              color="$caption"
              typography="caption"
              wordBreak="keep-all"
            >
              {note}
            </Text>
          ))}
          {eventsError && (
            <FieldError id={FIELDS.EVENTS_REQUIRED}>{eventsError}</FieldError>
          )}
        </VStack>
        <Field
          error={timeoutError}
          id={FIELDS.TIMEOUT_INVALID}
          label={words.timeout}
        >
          <Flex alignItems="center" gap="8px">
            <Box w="96px">
              <TextInput
                aria-describedby={
                  timeoutError ? `${FIELDS.TIMEOUT_INVALID}-error` : undefined
                }
                id={FIELDS.TIMEOUT_INVALID}
                inputMode="numeric"
                invalid={Boolean(timeoutError)}
                maxLength={2}
                onChange={({ currentTarget }) =>
                  change(
                    {
                      timeoutSeconds: Number(
                        currentTarget.value.replace(/\D/g, ''),
                      ),
                    },
                    'TIMEOUT_INVALID',
                  )
                }
                value={draft.timeoutSeconds || ''}
              />
            </Box>
            <Text color="$text" typography="body">
              {words.seconds}
            </Text>
          </Flex>
        </Field>
        <Flex>
          <LabeledCheckbox
            checked={draft.allowPrivateNetworks}
            onChange={(allowPrivateNetworks) =>
              change({ allowPrivateNetworks }, 'PRIVATE_ADDRESS')
            }
          >
            {words.allowPrivate}
          </LabeledCheckbox>
        </Flex>
      </ModalBody>
      <ModalActions>
        <Button onClick={close} variant="secondary">
          {text.cancel}
        </Button>
        <Button aria-busy={pending} disabled={pending || waiting} type="submit">
          {webhook ? words.save : words.add}
        </Button>
      </ModalActions>
    </ModalForm>
  )
}
