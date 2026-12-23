import { Center } from '@devup-ui/react'
import { LockSimpleIcon } from '@phosphor-icons/react/dist/ssr/LockSimple'
import { QuestionIcon } from '@phosphor-icons/react/dist/ssr/Question'
import { WarningIcon } from '@phosphor-icons/react/dist/ssr/Warning'

import type { ErrorKind } from './error-text'

const ICONS = {
  failed: WarningIcon,
  forbidden: LockSimpleIcon,
  missing: QuestionIcon,
}

export function ErrorIcon({ kind }: { kind: ErrorKind }) {
  const Icon = ICONS[kind]
  return (
    <Center
      aria-hidden="true"
      bg={kind === 'failed' ? '$errorBg' : '$gray100'}
      borderRadius="32px"
      boxSize="64px"
      color={kind === 'failed' ? '$error' : '$caption'}
    >
      <Icon size={32} />
    </Center>
  )
}
