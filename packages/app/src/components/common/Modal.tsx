'use client'

import { Box, Button, Flex, keyframes, Text, VStack } from '@devup-ui/react'
import { XIcon } from '@phosphor-icons/react/dist/ssr/X'
import {
  createContext,
  type FormEvent,
  type ReactNode,
  useContext,
  useEffect,
  useId,
  useLayoutEffect,
  useRef,
  useState,
} from 'react'

import { hovers } from '@/lib/hover'
import { useLocale } from '@/lib/locale'
import { dismissError } from '@/lib/toast'

import { LeaveGuard } from './LeaveGuard'
import { ToastArea } from './ToastArea'

const fadeIn = keyframes({ from: { opacity: 0 } })
const fadeOut = keyframes({ to: { opacity: 0 } })
const grow = keyframes({ from: { opacity: 0, transform: 'scale(0.96)' } })
const shrink = keyframes({ to: { opacity: 0, transform: 'scale(0.96)' } })

const CloseContext = createContext(() => {})

/** Whether someone has closed the surrounding modal, which is still on its way out. */
const ClosingContext = createContext(false)

/** Closes the surrounding modal the way its X button does. */
export const useCloseModal = () => useContext(CloseContext)

/** Marks the part that scrolls, and says whether there is more below. */
const BODY = 'data-modal-body'

/** Between the paddings of a dialog, which keeps 16px from the edges of the screen. */
const ROOM = 'calc(100dvh - 80px)'

/** What the keyboard can reach. From there it scrolls what is around it. */
const CONTROLS = 'a[href], button, input, select, textarea, [tabindex]'

/** What people fill in. Searching is only one way to choose, and needs no keyboard on screen. */
const FIELDS = ['input', 'select', 'textarea']
  .map(
    (field) =>
      `${field}:not([type=checkbox], [type=file], [type=radio], [type=search], :disabled, [readonly])`,
  )
  .join()

/** What tells people something: an `Alert`, and what a `Field` says below its control. */
const MESSAGES = [
  '[role=alert]',
  '[role=status]',
  '[id$="-error"]',
  '[id$="-note"]',
  '[id$="-warning"]',
].join()

const reveal = (message?: Element | null) =>
  message?.scrollIntoView({ block: 'nearest' })

/**
 * Dialog that is open while it is mounted. Esc, X, and `useCloseModal` close it;
 * a press outside does not, so nothing typed is lost.
 * Figma: 10:4444, and MD-01 to MD-03 (10:23344).
 */
export function Modal({
  children,
  describedBy,
  locked = false,
  long = false,
  medium = false,
  onClose,
  pairs = false,
  role,
  small = false,
  table = false,
  title,
  wide = false,
}: {
  children: ReactNode
  /** Id of the text to read out together with the title. */
  describedBy?: string
  /** Nobody can close it, as something is on its way that closing would not stop. */
  locked?: boolean
  /** Room for longer texts. */
  long?: boolean
  /** Room for a grid of pictures. The whole screen on mobile. */
  medium?: boolean
  /** Called once the closing animation is over, to unmount the modal. */
  onClose: () => void
  /** Room for two short choices next to each other. The whole screen on mobile. */
  pairs?: boolean
  /** For a dialog that interrupts and needs an answer. */
  role?: 'alertdialog'
  small?: boolean
  /** For the columns of a table. */
  table?: boolean
  title: string
  /** Room for two columns. The whole screen on mobile. */
  wide?: boolean
}) {
  const dialog = useRef<HTMLDialogElement>(null)
  const content = useRef<HTMLDivElement>(null)
  const [closing, setClosing] = useState(false)
  const titleId = useId()
  const locale = useLocale()
  const close = () => {
    // It was about what people have written here.
    dismissError()
    setClosing(true)
  }
  // Figma: 124:195685. Dialogs of more than 520px take all of a small screen.
  const large = medium || pairs || table || wide

  // Starts in the first field; on its own a dialog focuses the button that closes it.
  // Before it leaves the page, close it so focus returns to the button that opened it.
  useLayoutEffect(() => {
    const element = dialog.current
    element?.showModal()
    const field = element?.querySelector<HTMLElement>(FIELDS)
    // On a touch screen that would bring up the choices or the keyboard. They would cover
    // the title, and what people should read first in an alert.
    const covers =
      field?.tagName === 'SELECT' || element?.matches('[role=alertdialog]')
    if (!covers || hovers()) field?.focus()
    return () => element?.close()
  }, [])

  // A new message may be out of sight, behind the buttons. Figma: 124:195685.
  useEffect(() => {
    if (!content.current) return
    const observer = new MutationObserver((changes) => {
      const added = changes.flatMap(({ addedNodes }) => [...addedNodes])
      reveal(
        added.find(
          (node): node is Element =>
            node instanceof Element && node.matches(MESSAGES),
        ),
      )
    })
    observer.observe(content.current, { childList: true, subtree: true })
    return () => observer.disconnect()
  }, [])

  return (
    <Box
      ref={dialog}
      _backdrop={{
        animation: closing
          ? `${fadeOut} 160ms ease-in forwards`
          : `${fadeIn} 200ms ease-out`,
        bg: '$overlay',
      }}
      _motionReduce={{ animationDuration: '1ms' }}
      animation={
        closing ? `${shrink} 160ms ease-in forwards` : `${grow} 200ms ease-out`
      }
      aria-describedby={describedBy}
      aria-labelledby={titleId}
      as="dialog"
      bg="$containerBackground"
      border="none"
      borderRadius={[large ? '0' : '16px', '16px']}
      boxShadow="0 12px 32px $shadow"
      h={[large ? '100dvh' : 'fit-content', 'fit-content']}
      m={[large ? '0' : 'auto', 'auto']}
      maxH={[large ? '100dvh' : 'calc(100dvh - 32px)', 'calc(100dvh - 32px)']}
      maxW={
        wide
          ? '880px'
          : table
            ? '640px'
            : medium
              ? '680px'
              : pairs
                ? '560px'
                : long
                  ? '520px'
                  : small
                    ? '440px'
                    : '480px'
      }
      onAnimationEnd={(event: React.AnimationEvent<HTMLDialogElement>) => {
        if (closing && event.target === event.currentTarget) onClose()
      }}
      onCancel={(event: React.SyntheticEvent<HTMLDialogElement>) => {
        event.preventDefault()
        if (!locked) close()
      }}
      // Browsers close it at once if someone presses Esc again.
      onClose={({ currentTarget }: React.SyntheticEvent<HTMLDialogElement>) => {
        if (!currentTarget.isConnected || currentTarget.open) return
        if (locked) currentTarget.showModal()
        else onClose()
      }}
      // It has the focus itself if there is nothing to press.
      outline="none"
      p="24px"
      role={role}
      w={[large ? '100%' : 'calc(100% - 32px)', 'calc(100% - 32px)']}
    >
      <VStack
        ref={content}
        gap="24px"
        h={[large ? '100%' : 'auto', 'auto']}
        // Of a control that is refused again, whose message has been there.
        onFocus={({ target }: React.FocusEvent) => {
          if (target.matches('[aria-invalid=true]'))
            reveal(document.getElementById(`${target.id}-error`))
        }}
        selectors={{
          // Of a dialog that does not take all of the screen.
          [`&:has([${BODY}])`]: {
            maxH: [large ? 'none' : ROOM, ROOM],
          },
        }}
      >
        <Flex alignItems="center" gap="12px">
          <Text
            as="h2"
            color="$title"
            flex="1"
            id={titleId}
            m="0"
            typography="h2"
            wordBreak="keep-all"
          >
            {title}
          </Text>
          <Button
            _focusVisible={{ boxShadow: '0 0 0 2px $primary', outline: 'none' }}
            _hover={{ bg: '$gray100' }}
            alignItems="center"
            aria-label={locale === 'en' ? 'Close' : '닫기'}
            bg="transparent"
            border="none"
            borderRadius="8px"
            boxSize={['44px', '36px']}
            color="$text"
            cursor="pointer"
            display="flex"
            flexShrink={0}
            justifyContent="center"
            // The larger touch area keeps the icon and the title row in place.
            m={['-4px', '0']}
            onClick={close}
            p="0"
            type="button"
            visibility={locked ? 'hidden' : 'visible'}
          >
            <XIcon aria-hidden="true" size={20} />
          </Button>
        </Flex>
        <CloseContext value={close}>
          <ClosingContext value={closing}>{children}</ClosingContext>
        </CloseContext>
      </VStack>
      <ToastArea inDialog />
    </Box>
  )
}

/**
 * Everything between the title and the buttons of a modal. Only this part scrolls if the
 * screen is too small, so the buttons stay in reach. Figma: 225:55897, 344:202632.
 */
export function ModalBody({
  children,
  gap = '16px',
  id,
}: {
  children: ReactNode
  gap?: string
  /** For `describedBy` of the modal. */
  id?: string
}) {
  const body = useRef<HTMLDivElement>(null)
  const end = useRef<HTMLDivElement>(null)
  const [hasMore, setHasMore] = useState(false)
  /** Whether only its own focus lets the keyboard scroll it. */
  const [isAlone, setAlone] = useState(false)

  useEffect(() => {
    if (!body.current || !end.current) return
    const own = body.current
    const observer = new IntersectionObserver(
      ([{ isIntersecting }]) => {
        setHasMore(!isIntersecting)
        if (!isIntersecting) setAlone(!own.querySelector(CONTROLS))
      },
      { root: own },
    )
    observer.observe(end.current)
    return () => observer.disconnect()
  }, [])

  return (
    <Box
      ref={body}
      {...{ [BODY]: hasMore ? 'more' : '' }}
      _focusVisible={{ boxShadow: 'inset 0 0 0 2px $primary' }}
      flex="1"
      // Up to the edges of the dialog, with room for the focus of its controls.
      m="-4px -24px"
      minH="0"
      outline="none"
      overflowY="auto"
      // Pulling down at the top would otherwise reload the page on a phone, and what someone has
      // typed would be gone.
      overscrollBehavior="contain"
      p="4px 24px"
      scrollPaddingBlock="8px"
      tabIndex={isAlone ? 0 : undefined}
    >
      <VStack gap={gap} id={id}>
        {children}
      </VStack>
      <Box ref={end} aria-hidden="true" h="1px" mt="-1px" />
    </Box>
  )
}

/**
 * A form with a `ModalBody` and `ModalActions` in it. While something in it has `changed`,
 * going back and closing the tab ask first. Esc, X, and the button that cancels do not.
 */
export function ModalForm({
  changed = false,
  children,
  onSubmit,
}: {
  /** Whether people have written something that is not saved. */
  changed?: boolean
  children: ReactNode
  onSubmit: (event: FormEvent) => void
}) {
  const closing = useContext(ClosingContext)
  return (
    <VStack
      as="form"
      flex="1"
      gap="24px"
      minH="0"
      noValidate
      onSubmit={onSubmit}
    >
      {children}
      {changed && !closing && <LeaveGuard />}
    </VStack>
  )
}

/** Buttons at the end of a modal. They share the row evenly on mobile. */
export function ModalActions({ children }: { children: ReactNode }) {
  return (
    <Flex
      flexWrap="wrap"
      gap="12px"
      justifyContent="flex-end"
      pos="relative"
      selectors={{
        // Below each other where they do not fit side by side.
        '& > button': { flex: ['1 1 48px', '0 0 auto'] },
        // Not every device shows a scroll bar.
        [`[${BODY}=more] ~ &::before`]: {
          bg: '$borderLight',
          content: '""',
          h: '1px',
          left: '-24px',
          pos: 'absolute',
          right: '-24px',
          top: '-13px',
        },
      }}
    >
      {children}
    </Flex>
  )
}
