'use client'

import { Text } from '@devup-ui/react'
import { useRouter } from 'next/navigation'
import { useEffect, useState } from 'react'

import { Button } from '@/components/common/Button'
import { Modal, ModalActions, useCloseModal } from '@/components/common/Modal'
import { useLocale } from '@/lib/locale'
import { SIGNING_OUT } from '@/lib/session'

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

/** Asks before a link or a closed tab throws edits away. Figma: MD-02. */
export function LeaveGuard() {
  const text = TEXT[useLocale()]
  const router = useRouter()
  const [target, setTarget] = useState<string | null>(null)

  useEffect(() => {
    const onUnload = (event: BeforeUnloadEvent) => event.preventDefault()
    // Runs before the router sees the click.
    const onClick = (event: MouseEvent) => {
      const link =
        event.target instanceof Element && event.target.closest('a[href]')
      if (
        !(link instanceof HTMLAnchorElement) ||
        event.button ||
        event.metaKey ||
        event.ctrlKey ||
        event.shiftKey ||
        event.altKey ||
        link.target === '_blank' ||
        link.hasAttribute('download') ||
        link.origin !== window.location.origin ||
        // A jump within the page.
        link.pathname + link.search ===
          window.location.pathname + window.location.search
      ) {
        return
      }
      event.preventDefault()
      event.stopPropagation()
      setTarget(link.getAttribute('href'))
    }
    // Nobody may hold up the end of a session.
    const allowUnload = () =>
      window.removeEventListener('beforeunload', onUnload)
    window.addEventListener(SIGNING_OUT, allowUnload)
    window.addEventListener('beforeunload', onUnload)
    document.addEventListener('click', onClick, true)
    return () => {
      allowUnload()
      window.removeEventListener(SIGNING_OUT, allowUnload)
      document.removeEventListener('click', onClick, true)
    }
  }, [])

  if (target === null) return null
  return (
    <Modal
      describedBy="leave-description"
      onClose={() => setTarget(null)}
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
      <Choices onLeave={() => router.push(target)} text={text} />
    </Modal>
  )
}
