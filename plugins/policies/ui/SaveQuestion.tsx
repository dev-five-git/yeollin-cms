import { Text } from '@devup-ui/react'
import type { ReactNode } from 'react'

import { NameList } from '@/components/common/NameList'
import { Question } from '@/components/common/Question'
import { WholeDays } from '@/components/common/WholeDays'
import { nativeName } from '@/lib/content-edit'
import { daysBefore } from '@/lib/days'

import type { VersionSummary } from './api'
import type { PoliciesText } from './policies-text'

export type Asked = 'now' | 'plan' | 'publish'

/** What cannot be taken back, or shows on the site. Figma: 263:112167, 263:112672, and 263:115057. */
export function SaveQuestion({
  asked,
  busy,
  effectiveOn,
  finishing,
  inForce,
  name,
  onClose,
  onConfirm,
  text,
  unfinished,
  warning,
}: {
  asked: Asked
  busy: boolean
  effectiveOn: string
  /** Codes of the languages that go to the site. */
  finishing: string[]
  /** The version whose place it takes. */
  inForce: VersionSummary | null
  /** Of the version. */
  name: string
  onClose: () => void
  onConfirm: () => void
  text: PoliciesText
  /** Codes of the languages that do not go to the site yet. */
  unfinished: string[]
  /** What else happens once the version is in force. */
  warning?: ReactNode
}) {
  const words = text.question
  const languages = finishing.map(nativeName)
  const { confirm, note, title } = {
    now: {
      confirm: words.nowConfirm,
      note: words.nowText,
      title: words.nowTitle,
    },
    plan: { confirm: text.save, note: words.planText, title: words.planTitle },
    publish: {
      confirm: words.publish,
      note: words.publishText,
      title: words.publishTitle(languages),
    },
  }[asked]
  const left = unfinished.map(nativeName)
  const more = [
    asked === 'now' &&
      inForce &&
      words.replaced(inForce.number, daysBefore(effectiveOn, 1)),
    asked !== 'publish' && left.length > 0 && words.unfinished(left),
  ].filter((one) => typeof one === 'string')
  return (
    <Question
      busy={busy}
      cancel={text.cancel}
      confirm={confirm}
      onClose={onClose}
      onConfirm={onConfirm}
      title={title}
    >
      <NameList
        more={String}
        names={[
          `${name} · ${asked === 'publish' ? languages.join(' · ') : text.from(effectiveOn)}`,
        ]}
      />
      <Text color="$text" typography="body" wordBreak="keep-all">
        {note}
      </Text>
      {asked !== 'publish' && warning}
      {more.length > 0 && (
        <Text color="$caption" typography="caption" wordBreak="keep-all">
          <WholeDays>{more.join(' ')}</WholeDays>
        </Text>
      )}
    </Question>
  )
}
