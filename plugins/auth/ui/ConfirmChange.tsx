'use client'

import { Text } from '@devup-ui/react'

import { Alert } from '@/components/common/Alert'
import { Button } from '@/components/common/Button'
import {
  Modal,
  ModalActions,
  ModalBody,
  useCloseModal,
} from '@/components/common/Modal'
import { parts } from '@/plugin-parts/account'

import type { Administrator, Role } from './administrators-api'
import type { AdministratorsText } from './administrators-text'

/** What someone is about to do to an account. */
export type Change = { account: Administrator } & (
  { kind: 'delete' | 'otp' | 'password' } | { kind: 'role'; role: Role }
)

/** Figma: 238:60269, 238:60494, 56:31769, and 238:60719. */
export function ConfirmChange({
  busy,
  change,
  onClose,
  onConfirm,
  otpRequired,
  text,
}: {
  busy: boolean
  change: Change
  onClose: () => void
  onConfirm: () => void
  /** Everyone at this site needs two-step verification. */
  otpRequired: boolean
  text: AdministratorsText
}) {
  const { account, kind } = change
  const { name, username } = account
  const words = text[kind]
  return (
    <Modal
      describedBy="confirm-change"
      onClose={onClose}
      role="alertdialog"
      title={kind === 'role' ? text.role.title[change.role] : text[kind].title}
    >
      <ModalBody id="confirm-change">
        {kind === 'otp' ? (
          <>
            <Text color="$text" typography="body" wordBreak="keep-all">
              {text.otp.text(name ? `${name}(${username})` : username)}
            </Text>
            <Alert
              {...text.otp[otpRequired ? 'required' : 'optional'](
                name ?? username,
              )}
              tone="info"
            />
          </>
        ) : (
          <>
            <Text
              bg="$gray100"
              borderRadius="8px"
              color="$title"
              overflowWrap="anywhere"
              px="16px"
              py="12px"
              typography="body600"
            >
              {name ? `${name} (${username})` : username}
            </Text>
            <Text color="$text" typography="body" wordBreak="keep-all">
              {kind === 'role' ? text.role.text[change.role] : text[kind].text}
            </Text>
          </>
        )}
        {kind === 'delete' && (
          <>
            {Object.entries(parts).map(([plugin, { DeleteNote }]) => (
              <DeleteNote key={plugin} username={username} />
            ))}
            <Text color="$caption" typography="caption">
              {text.delete.note}
            </Text>
          </>
        )}
      </ModalBody>
      <ModalActions>
        <Cancel>{text.cancel}</Cancel>
        <Button
          aria-busy={busy}
          disabled={busy}
          onClick={onConfirm}
          variant={kind === 'delete' ? 'danger' : 'primary'}
        >
          {words.confirm}
        </Button>
      </ModalActions>
    </Modal>
  )
}

function Cancel({ children }: { children: string }) {
  return (
    <Button onClick={useCloseModal()} variant="secondary">
      {children}
    </Button>
  )
}
