'use client'

import { Text, VStack } from '@devup-ui/react'
import { queryOptions, useQuery } from '@tanstack/react-query'

import { Alert } from '@/components/common/Alert'
import { RadioGroup } from '@/components/common/RadioGroup'
import { Switch } from '@/components/common/Switch'
import { type Locale, useLocale } from '@/lib/locale'
import type { PluginConsent } from '@/lib/plugin-parts'

import { membersKey, request } from './api'

const ASKS = ['nothing', 'required', 'optional'] as const
type Asks = (typeof ASKS)[number]

interface Document {
  asks: Asks
  /** Whether a version is in force, so that people are asked at all. */
  inForce: boolean
  kindId: string
  /** Someone has answered already. */
  locked: boolean
  /** Members who have not agreed to any version. */
  withoutConsent: number
}

const TEXT = {
  en: {
    again: {
      help: 'While this is on, members who agreed to an earlier version have to agree again when they sign in for the first time after this one is in force. The page of the member keeps both.',
      label: 'Ask again',
      name: 'Ask members who agreed to this kind again',
      off: 'Do not ask again',
      on: 'Ask members who agreed to this kind again',
    },
    asks: {
      nothing: 'Only tell',
      optional: 'Can refuse',
      required: 'Has to agree',
    } satisfies Record<Asks, string>,
    first: {
      now: 'They are asked when they sign in, as soon as you save.',
      onDay: 'They are asked when they sign in from that day on.',
      title: (count: string) => `${count} current members have to agree`,
    },
    help: 'Nobody can join without agreeing to what is required. People can refuse what is not.',
    kind: {
      text: 'They are asked as soon as you save. Your site decides what they cannot do before they agree.',
      title: (count: string) =>
        `${count} current members have to agree when they sign in the next time`,
    },
    label: 'Consent of members',
    locked: 'Members have answered already, so it cannot change.',
    more: {
      now: 'Those who agreed to an earlier version are asked when they sign in, as soon as you save.',
      onDay:
        'Those who agreed to an earlier version are asked when they sign in from that day on.',
      title: (count: string) => `${count} members have to agree again`,
    },
  },
  ko: {
    again: {
      help: '켜 두면 이 버전이 시행된 뒤 이전 버전에 동의한 회원은 첫 로그인 때 다시 동의해야 합니다. 동의하면 회원 상세의 동의 내역에 새 버전으로 남습니다.',
      label: '다시 동의 받기',
      name: '이 종류에 동의한 회원에게 다시 동의 받기',
      off: '다시 동의 받지 않음',
      on: '이 종류에 동의한 회원에게 다시 동의 받기',
    },
    asks: {
      nothing: '알리기만 함',
      optional: '선택 동의',
      required: '필수 동의',
    },
    first: {
      now: '저장하면 바로 로그인할 때 묻습니다.',
      onDay: '시행일부터 로그인할 때 묻습니다.',
      title: (count: string) => `이미 가입한 회원 ${count}명이 동의해야 합니다`,
    },
    help: '필수 동의는 동의해야 가입할 수 있고, 선택 동의는 거부해도 가입할 수 있습니다.',
    kind: {
      text: '저장하면 바로 묻기 시작합니다. 동의하기 전에 무엇을 막을지는 고객사 사이트가 정합니다.',
      title: (count: string) =>
        `이미 가입한 회원 ${count}명이 다음 로그인 때 동의해야 합니다`,
    },
    label: '회원 동의',
    locked: '동의 여부를 답한 회원이 있어 바꿀 수 없습니다.',
    more: {
      now: '이전 버전에 동의한 회원에게 저장하면 바로 로그인할 때 묻습니다.',
      onDay: '이전 버전에 동의한 회원에게 시행일부터 로그인할 때 묻습니다.',
      title: (count: string) => `회원 ${count}명이 다시 동의해야 합니다`,
    },
  },
} satisfies Record<Locale, unknown>

const documentsQuery = queryOptions({
  queryFn: () =>
    request<{ documents: Document[]; members: number }>('/documents'),
  queryKey: [...membersKey, 'documents'],
  // Members answer all the time.
  staleTime: 0,
})

/** What members are asked about a kind of text, with how many members there are. */
function useDocument(id?: string) {
  const { data } = useQuery(documentsQuery)
  const document = data?.documents.find(({ kindId }) => kindId === id)
  return { document, members: data?.members ?? 0 }
}

function Heading({
  help,
  id,
  label,
}: {
  help: string
  id: string
  label: string
}) {
  return (
    <VStack>
      <Text color="$title" typography="body600">
        {label}
      </Text>
      <Text color="$caption" id={id} typography="caption" wordBreak="keep-all">
        {help}
      </Text>
    </VStack>
  )
}

/** Figma: 36:17599, 124:182550, 292:156773, and 292:158563. */
const KindField: PluginConsent['KindField'] = ({ id, onChange, value }) => {
  const text = TEXT[useLocale()]
  const { document } = useDocument(id)
  const {
    asks = 'nothing',
    inForce,
    locked = false,
    withoutConsent = 0,
  } = document ?? {}
  const chosen = ASKS.find((one) => one === value) ?? asks
  return (
    <VStack gap="16px">
      <VStack gap="8px">
        <Heading
          help={locked ? text.locked : text.help}
          id="consent-help"
          label={text.label}
        />
        <RadioGroup
          describedBy="consent-help"
          disabled={locked || (id !== undefined && !document)}
          gap="8px 20px"
          label={text.label}
          name="consent"
          onChange={onChange}
          options={ASKS.map((one) => ({ label: text.asks[one], value: one }))}
          value={chosen}
          vertical="phone"
        />
      </VStack>
      {chosen === 'required' &&
        asks !== 'required' &&
        inForce &&
        withoutConsent > 0 && (
          <Alert
            description={text.kind.text}
            title={text.kind.title(withoutConsent.toLocaleString())}
            tone="warning"
          />
        )}
    </VStack>
  )
}

/** Figma: 56:37418. */
const VersionField: PluginConsent['VersionField'] = ({
  asksAgain,
  kind,
  onChange,
}) => {
  const text = TEXT[useLocale()].again
  const { document } = useDocument(kind)
  if (document?.asks !== 'required') return null
  return (
    <VStack gap="8px">
      <Heading help={text.help} id="ask-again-help" label={text.label} />
      <Switch
        checked={asksAgain}
        disabled={!onChange}
        label={text.name}
        onChange={(on) => onChange?.(on)}
        words={text}
      />
    </VStack>
  )
}

/** Figma: 292:158845 and 292:159059. */
const VersionWarning: PluginConsent['VersionWarning'] = ({
  asksAgain,
  atOnce,
  first,
  kind,
}) => {
  const locale = useLocale()
  const { document, members } = useDocument(kind)
  if (document?.asks !== 'required' || (!first && !asksAgain)) return null
  const text = TEXT[locale][first ? 'first' : 'more']
  const count = first
    ? document.withoutConsent
    : members - document.withoutConsent
  if (count === 0) return null
  return (
    <Alert
      description={atOnce ? text.now : text.onDay}
      title={text.title(count.toLocaleString())}
      tone="warning"
    />
  )
}

export const consent: PluginConsent = {
  begin: ASKS[0],
  KindField,
  readVersion: (id) =>
    request<{ asksAgain: boolean }>(`/documents/versions/${id}`).then(
      ({ asksAgain }) => asksAgain,
      // The text is worth showing without it.
      () => true,
    ),
  renameNote: {
    en: 'Versions that have taken effect and the consents of members stay as they are with another name.',
    ko: '이름을 바꿔도 시행된 버전의 내용과 회원의 동의 기록은 그대로입니다.',
  },
  saveKind: async (id, asks) => {
    await request(`/documents/${id}`, 'PATCH', { asks })
  },
  saveVersion: async (id, asksAgain) => {
    await request(`/documents/versions/${id}`, 'PATCH', { asksAgain })
  },
  VersionField,
  VersionWarning,
}
