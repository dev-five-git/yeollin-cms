'use client'

import { Text } from '@devup-ui/react'

import { Button } from '@/components/common/Button'
import { Modal, ModalActions, useCloseModal } from '@/components/common/Modal'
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

function Choices({
  onLeave,
  text,
}: {
  onLeave: () => void
  text: typeof TEXT.ko
}) {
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
}: {
  onLeave: () => void
  onStay: () => void
}) {
  const text = TEXT[useLocale()]
  return (
    <Modal
      describedBy="leave-description"
      onClose={onStay}
      role="alertdialog"
      small
      title={text.title}
    >
      <Text
        color="$text"
        id="leave-description"
        typography="body"
        wordBreak="keep-all"
      >
        {text.description}
      </Text>
      <Choices onLeave={onLeave} text={text} />
    </Modal>
  )
}
