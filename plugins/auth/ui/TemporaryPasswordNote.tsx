'use client'

import { Flex, VStack } from '@devup-ui/react'
import { CopyIcon } from '@phosphor-icons/react/dist/ssr/Copy'

import { Alert } from '@/components/common/Alert'
import { Button } from '@/components/common/Button'
import { Field } from '@/components/common/Field'
import {
  Modal,
  ModalActions,
  ModalBody,
  ModalGuard,
  useCloseModal,
} from '@/components/common/Modal'
import { TextField, TextInput } from '@/components/common/TextField'
import { copyText } from '@/lib/clipboard'

import type { TemporaryPassword } from './administrators-api'
import type { AdministratorsText } from './administrators-text'

/** These are here to be read, unlike values that only cannot be changed. */
const READABLE = { color: 'var(--text)' }

/** Shows a temporary password for the only time. Figma: 56:32089 and 367:137637. */
export function TemporaryPasswordNote({
  onClose,
  text,
  told: { temporaryPassword, user },
}: {
  onClose: () => void
  text: AdministratorsText
  told: TemporaryPassword
}) {
  const words = text.temporary
  return (
    <Modal
      describedBy="temporary-warning"
      onClose={onClose}
      role="alertdialog"
      title={words.title}
    >
      <ModalBody>
        <TextField
          id="temporary-username"
          label={text.create.username}
          readOnly
          style={READABLE}
          value={user.username}
        />
        <Field id="temporary-password" label={words.password}>
          <Flex gap="12px">
            <VStack flex="1" minW="0">
              <TextInput
                id="temporary-password"
                onFocus={({ currentTarget }) => currentTarget.select()}
                readOnly
                style={READABLE}
                value={temporaryPassword}
              />
            </VStack>
            <Button
              icon={
                <Flex color="$caption">
                  <CopyIcon aria-hidden="true" size={20} />
                </Flex>
              }
              onClick={() =>
                copyText(temporaryPassword, words.copied, words.copyFailed)
              }
              variant="secondary"
            >
              {words.copy}
            </Button>
          </Flex>
        </Field>
        <div id="temporary-warning">
          <Alert {...words.warning} tone="warning" />
        </div>
      </ModalBody>
      <ModalActions>
        <Done>{words.confirm}</Done>
      </ModalActions>
      <ModalGuard changed text={words.leaving} />
    </Modal>
  )
}

function Done({ children }: { children: string }) {
  return <Button onClick={useCloseModal()}>{children}</Button>
}
