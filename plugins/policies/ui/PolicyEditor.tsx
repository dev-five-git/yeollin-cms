'use client'

import { Box, Flex, Text, VStack } from '@devup-ui/react'
import { CopyIcon } from '@phosphor-icons/react/dist/ssr/Copy'
import { useQuery } from '@tanstack/react-query'
import { useState } from 'react'

import { Alert } from '@/components/common/Alert'
import { Button } from '@/components/common/Button'
import { FieldError } from '@/components/common/Field'
import { Skeleton } from '@/components/common/Skeleton'
import { RichTextEditor } from '@/components/editor/RichTextEditor'
import { RichTextView } from '@/components/editor/RichTextView'
import {
  EntryEditor,
  type EntryKind,
  type Errors,
  type FieldsProps,
} from '@/components/entry/EntryEditor'
import type { EntryRequest } from '@/components/entry/request'
import { ErrorPage } from '@/components/error/ErrorPage'
import { PageBody } from '@/components/layout/PageBody'
import {
  ContentRequestError,
  type ContentTranslation,
  type LanguageState,
} from '@/lib/content'
import { isEmpty } from '@/lib/content-draft'
import { nativeName } from '@/lib/content-edit'
import { todayAt } from '@/lib/days'
import { useVisit } from '@/lib/leave'
import { useLocale } from '@/lib/locale'
import { nameOf } from '@/lib/names'
import { plainText, type RichText } from '@/lib/rich-text'
import { siteLanguagesQuery, siteQuery } from '@/lib/site'
import { showToast } from '@/lib/toast'
import { parts as consents } from '@/plugin-parts/consent'

import {
  isStarted,
  newAddress,
  nextNumber,
  POLICIES_PATH,
  policiesQuery,
  type PolicyFields,
  type PolicyKind,
  type Version,
  versionAddress,
  versionQuery,
  versionRequest,
} from './api'
import { EffectiveCard, type Shared } from './EffectiveCard'
import { type PoliciesText, policiesText, VERSION } from './policies-text'
import { type Asked, SaveQuestion } from './SaveQuestion'
import { StatusBadge } from './StatusBadge'
import { VersionsCard } from './VersionsCard'

/** What people write in one language. */
interface Written {
  body: RichText
}

const BLANK: Written = { body: { html: '' } }

/** What a plugin of the build asks people about these texts, if there is one. */
const [consent] = Object.values(consents)

/**
 * Whether people have to agree again is up to the plugin that asks them. It has to know
 * before the version takes effect, which may be as soon as the version has a day.
 */
const withConsent = (): EntryRequest => {
  /** One that was only saved in part. Saving again goes on with it. */
  let begun: undefined | Version
  const send: EntryRequest = async <T,>(
    path: string,
    method = 'GET',
    body?: object,
  ): Promise<T> => {
    const isVersion = /^\/[^/]+$/.test(path)
    if (!consent || (path !== '' && !isVersion) || method === 'DELETE') {
      return versionRequest<T>(path, method, body)
    }
    if (method === 'GET') {
      const id = path.slice(1)
      const [version, asksAgain] = await Promise.all([
        versionRequest<Version>(path),
        consent.readVersion(id),
      ])
      return { ...version, asksAgain } as T
    }
    const { asksAgain, effectiveOn, ...rest } = body as Partial<Shared>
    const changesDay = effectiveOn !== undefined && { effectiveOn }
    if (path !== '') {
      if (asksAgain !== undefined)
        await consent.saveVersion(path.slice(1), asksAgain)
      const version =
        changesDay || Object.keys(rest).some((name) => name !== 'base')
          ? await versionRequest<Version>(path, method, {
              ...rest,
              ...changesDay,
            })
          : await versionRequest<Version>(path)
      return {
        ...version,
        asksAgain: asksAgain ?? (await consent.readVersion(version.id)),
      } as T
    }
    if (begun) {
      const { contentEdit, id, optionsEdit } = begun
      try {
        const { fields } = rest as { fields?: PolicyFields }
        const version = await send<T>(`/${id}`, 'PUT', {
          asksAgain: asksAgain !== false,
          base: {
            content: contentEdit.revision,
            options: optionsEdit.revision,
          },
          effectiveOn: effectiveOn ?? '',
          fields,
        })
        begun = undefined
        return version
      } catch (cause) {
        const isGone =
          cause instanceof ContentRequestError && cause.status === 404
        if (!isGone) throw cause
        // Someone has deleted it since.
        begun = undefined
      }
    }
    // Every version asks again unless someone says otherwise.
    if (asksAgain !== false) {
      const version = await versionRequest<Version>('', method, {
        ...rest,
        ...changesDay,
      })
      return { ...version, asksAgain: true } as T
    }
    let version = await versionRequest<Version>('', method, rest)
    begun = version
    await consent.saveVersion(version.id, false)
    if (effectiveOn) {
      version = await versionRequest<Version>(`/${version.id}`, 'PUT', {
        effectiveOn,
      })
    }
    begun = undefined
    return { ...version, asksAgain: false } as T
  }
  return send
}

/** Writes a version of a policy, or shows it. Figma: SI-05 (10:36855). */
export function PolicyEditor({
  from,
  id,
  kindId,
  ...props
}: {
  /** ID of the version that a new one begins with. */
  from: string | null
  /** Null for a new one. */
  id: string | null
  /** Of a new one. */
  kindId: string | null
  /** To begin with, if it is not the default one. */
  language: string | null
  onClose: () => void
}) {
  const text = policiesText(useLocale())
  const kinds = useQuery(policiesQuery)
  const wanted = id ?? from
  const version = useQuery({
    ...versionQuery(wanted ?? ''),
    enabled: wanted !== null,
  })
  const loaded = version.data
  const kind = kinds.data?.find(
    (one) => one.id === (id === null ? kindId : loaded?.kindId),
  )
  const waits = kinds.isPending || (wanted !== null && version.isPending)
  if (!waits && !kind) return <ErrorPage kind="missing" />
  if (waits || !kind) {
    return (
      <PageBody
        back={{ href: POLICIES_PATH, label: text.back }}
        title={text.title}
      >
        <Box
          bg="$containerBackground"
          border="solid 1px $borderLight"
          borderRadius="12px"
          p="24px"
        >
          <Skeleton height="12px" width="320px" />
        </Box>
      </PageBody>
    )
  }
  return (
    <Editor
      {...props}
      id={id}
      kind={kind}
      origin={id === null ? loaded : undefined}
      saved={id === null ? undefined : loaded}
      text={text}
    />
  )
}

function Editor({
  id,
  kind,
  origin,
  saved,
  text,
  ...props
}: {
  id: string | null
  kind: PolicyKind
  language: string | null
  onClose: () => void
  /** What a new one begins with. */
  origin?: Version
  /** The one on the screen, as it was loaded. */
  saved?: Version
  text: PoliciesText
}) {
  const locale = useLocale()
  const visit = useVisit()
  const site = useQuery(siteQuery).data
  const owner = useQuery(siteLanguagesQuery).data?.[0] ?? 'ko'
  const today = todayAt(site?.timeZone ?? 'Asia/Seoul')
  const [asked, setAsked] = useState<Asked>()
  const [request] = useState(withConsent)

  const { inForce, next } = kind
  const status = saved?.status ?? 'draft'
  const started = isStarted(status)
  const number = saved?.number ?? nextNumber(kind)
  const name = `${nameOf(kind.names, locale, owner)} v${number}`
  const start = saved?.effectiveOn ?? ''

  const isPublic = (code: string) => saved?.publicIn.includes(code) ?? true
  /** Visitors have read it, or nobody can write it anymore. */
  const isFrozen = (code: string, state: LanguageState) =>
    status === 'past' ||
    (status === 'inForce' &&
      (code === owner || (state === 'complete' && isPublic(code))))
  const lateError =
    inForce?.effectiveOn &&
    text.effective.late(inForce.number, inForce.effectiveOn)

  const entry: EntryKind<Version, Written, Shared> = {
    begin: { asksAgain: true, effectiveOn: '' },
    blank: BLANK,
    bodyOf: ({ body }) => ({ fields: { body } }),
    differences: (mine, latest) => [
      {
        label: text.body.label,
        latest: plainText(latest.written.body),
        mine: plainText(mine.written.body),
        part: 'content',
      },
      {
        label: text.effective.label,
        latest: latest.shared.effectiveOn,
        mine: mine.shared.effectiveOn,
        part: 'options',
      },
    ],
    extra: { from: origin?.id, kindId: kind.id },
    failure: (code) => {
      if (code === 'NOT_AFTER_CURRENT') {
        const errors: Errors = {
          effectiveOn: lateError || text.effective.tooEarly,
        }
        return { errors }
      }
      const note = { IN_FORCE: text.inForce, VERSION_EXISTS: text.exists }[code]
      if (!note) return
      showToast(note, 'error')
      const errors: Errors = {}
      return { errors }
    },
    id: 'policy',
    isShown: (version) => version.effectiveOn !== null,
    locked: ({ body }) => (isEmpty(body) ? text.translation.locked : undefined),
    nameOf: () => name,
    noun: VERSION,
    order: ['body', 'effectiveOn'],
    reasons: { body: ['body', text.body.needed] },
    request,
    savedNote: (outdated) => {
      const gone = outdated.filter(isPublic).map(nativeName)
      return status === 'planned' && gone.length > 0
        ? text.outdated(gone)
        : undefined
    },
    // A draft can do without a text.
    settles: () => ['body'],
    sharedOf: ({ asksAgain = true, effectiveOn }) => ({
      asksAgain,
      effectiveOn: effectiveOn ?? '',
    }),
    shownFirst: true,
    sourceTitle: (language) =>
      locale === 'en'
        ? `The ${language} text has changed`
        : `${language} 원문이 바뀌었습니다`,
    text,
    textIn: (code) => {
      if (!started) return text
      const [help, sourceNote] = isPublic(code)
        ? [text.translation.late, text.sourceLate]
        : [text.hidden.help, text.hidden.source]
      return {
        ...text,
        sourceNote: () => sourceNote(nativeName(owner)),
        translation: { ...text.translation, help },
      }
    },
    writtenOf: ({ fields }) => ({
      body: (fields as Partial<PolicyFields>).body ?? BLANK.body,
    }),
    wrong: ({ body }, { effectiveOn }) =>
      started
        ? {}
        : {
            ...(effectiveOn && isEmpty(body) && { body: text.body.needed }),
            ...(effectiveOn &&
              inForce?.effectiveOn &&
              lateError &&
              effectiveOn <= inForce.effectiveOn && { effectiveOn: lateError }),
          },
    wrongIn: ({ body }, complete) => ({
      ...(complete && isEmpty(body) && { body: text.body.error }),
    }),
  }

  const go = () => {
    if (next) visit(versionAddress(next.id))
    else visit(newAddress(kind.id, saved?.id))
  }
  const top = (code: string, state: LanguageState) => {
    if (!started) return
    const title = () => {
      if (!isFrozen(code, state)) {
        return isPublic(code)
          ? text.translation.open(nativeName(owner))
          : text.hidden.note(nativeName(code))
      }
      if (status !== 'past') return text.frozen
      return saved?.shownIn.includes(code)
        ? text.ended(start, saved.endedOn ?? '')
        : text.neverShown
    }
    return <Alert title={title()} tone="info" />
  }

  return (
    <EntryEditor
      {...props}
      aside={<VersionsCard before={number} kind={kind.id} text={text} />}
      badge={(version) => <StatusBadge status={version.status} text={text} />}
      buttons={({ readOnly }) =>
        started && (
          <Button
            icon={
              !next && (
                <Flex color={readOnly ? undefined : '$caption'}>
                  <CopyIcon aria-hidden="true" size={20} />
                </Flex>
              )
            }
            onClick={go}
            variant={readOnly && !next ? 'primary' : 'secondary'}
          >
            {next ? text.continue(next.number) : text.copy}
          </Button>
        )
      }
      dialogs={({ busy, finishing, save, unfinished, values }) =>
        asked && (
          <SaveQuestion
            asked={asked}
            busy={busy}
            effectiveOn={values.effectiveOn}
            finishing={finishing.filter(isPublic)}
            inForce={inForce}
            name={name}
            onClose={() => setAsked(undefined)}
            onConfirm={() => {
              setAsked(undefined)
              save()
            }}
            text={text}
            unfinished={unfinished}
            warning={
              consent && (
                <consent.VersionWarning
                  asksAgain={values.asksAgain}
                  atOnce={asked === 'now'}
                  first={kind.started === 0}
                  kind={kind.id}
                />
              )
            }
          />
        )
      }
      fields={(fields) => <Body {...fields} text={text} />}
      frozen={isFrozen}
      id={id}
      kind={entry}
      listAddress={POLICIES_PATH}
      newBadge={<StatusBadge status="draft" text={text} />}
      newTitle={name}
      onAsk={({ finishing, values: { effectiveOn } }) => {
        const question: Asked | undefined = started
          ? finishing.some(isPublic)
            ? 'publish'
            : undefined
          : effectiveOn && effectiveOn <= today
            ? 'now'
            : effectiveOn && !start
              ? 'plan'
              : undefined
        setAsked(question)
        return question !== undefined
      }}
      origin={
        origin && {
          item: origin,
          load: async (code) => {
            const translation = await versionRequest<ContentTranslation>(
              `/${origin.id}/translations/${code}`,
            )
            // Of an earlier version, only what visitors had counts as finished.
            return origin.status === 'past' && !origin.shownIn.includes(code)
              ? { ...translation, complete: false }
              : translation
          },
        }
      }
      removable={!started}
      shared={(shared) => (
        <EffectiveCard
          {...shared}
          consentOf={!started && kind.started > 0 ? kind.id : undefined}
          help={
            shared.onChange || shared.readOnly
              ? undefined
              : started
                ? text.effective.started
                : text.shared(shared.owner)
          }
          saved={start}
          text={text}
          today={today}
        />
      )}
      top={top}
      translate={() => BLANK}
    />
  )
}

function Body({
  errors,
  language,
  readOnly,
  text,
  version,
  write,
  written,
}: FieldsProps<Written> & { text: PoliciesText }) {
  return (
    <VStack
      as="section"
      bg="$containerBackground"
      border="solid 1px $borderLight"
      borderRadius="12px"
      gap="8px"
      id="policy-body"
      p={['16px', '24px']}
    >
      <Box
        id="policy-body-label"
        // The title of the page says it already.
        selectors={{
          '&': { clipPath: 'inset(50%)', position: 'absolute' },
        }}
      >
        {text.body.label}
      </Box>
      {readOnly ? (
        <Box
          bg="$gray100"
          border="solid 1px $border"
          borderRadius="8px"
          minH="362px"
          pb="24px"
          pt="20px"
          px={['16px', '24px']}
        >
          {isEmpty(written.body) ? (
            <Text color="$caption" typography="body">
              {text.body.blank}
            </Text>
          ) : (
            <RichTextView
              key={version}
              label={text.body.label}
              value={written.body}
            />
          )}
        </Box>
      ) : (
        <RichTextEditor
          key={version}
          invalid={Boolean(errors.body)}
          labelledBy="policy-body-label"
          onChange={(body) => write({ body })}
          placeholder={text.body.placeholder}
          suggestAlt={!language}
          tall
          value={written.body}
        />
      )}
      {errors.body && <FieldError id="policy-body">{errors.body}</FieldError>}
    </VStack>
  )
}
