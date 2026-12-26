'use client'

import { Text } from '@devup-ui/react'

import { Button } from '@/components/common/Button'
import {
  Modal,
  ModalActions,
  ModalBody,
  useCloseModal,
} from '@/components/common/Modal'
import { useLocale } from '@/lib/locale'

const TEXT = {
  en: {
    description: 'Your changes will be lost if you leave.',
    leave: 'Leave',
    stay: 'Keep editing',
    title: 'Your changes are not saved',
  },
  ko: {
    description: '나가면 바꾼 내용이 사라집니다.',
    leave: '나가기',
    stay: '계속 편집',
    title: '저장하지 않은 변경이 있습니다',
  },
}

export type LeaveText = (typeof TEXT)['ko']

function Choices({ onLeave, text }: { onLeave: () => void; text: LeaveText }) {
  const close = useCloseModal()
  return (
    <ModalActions>
      <Button onClick={onLeave} variant="secondary">
        {text.leave}
      </Button>
      <Button onClick={close}>{text.stay}</Button>
    </ModalActions>
  )
}

/** The question itself, for buttons that leave without a link. */
export function LeaveDialog({
  onLeave,
  onStay,
  text: given,
}: {
  onLeave: () => void
  onStay: () => void
  /** Where something else than edits would be lost. */
  text?: LeaveText
}) {
  const locale = useLocale()
  const text = given ?? TEXT[locale]
  return (
    <Modal
      describedBy="leave-description"
      onClose={onStay}
      role="alertdialog"
      small
      title={text.title}
    >
      <ModalBody>
        <Text
          color="$text"
          id="leave-description"
          typography="body"
          wordBreak="keep-all"
        >
          {text.description}
        </Text>
      </ModalBody>
      <Choices onLeave={onLeave} text={text} />
    </Modal>
  )
}
