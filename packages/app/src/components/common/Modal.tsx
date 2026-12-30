'use client'

import { Box, Button, Flex, keyframes, Text, VStack } from '@devup-ui/react'
import { XIcon } from '@phosphor-icons/react/dist/ssr/X'
import {
  createContext,
  type FormEvent,
  type MouseEvent,
  type PointerEvent,
  type ReactNode,
  type RefObject,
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

import { LeaveDialog, type LeaveText } from './LeaveDialog'
import { LeaveGuard } from './LeaveGuard'
import { ToastArea } from './ToastArea'

const fadeIn = keyframes({ from: { opacity: 0 } })
const fadeOut = keyframes({ to: { opacity: 0 } })
const grow = keyframes({ from: { opacity: 0, transform: 'scale(0.96)' } })
const shrink = keyframes({ to: { opacity: 0, transform: 'scale(0.96)' } })

const CloseContext = createContext(() => {})

/** What to do instead of closing at once if someone presses outside, while something would be lost. */
const OutsideContext = createContext<RefObject<(() => void) | null>>({
  current: null,
})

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

/** Whether a press is on what is behind the dialog, and not on its padding. */
const isOutside = ({
  clientX,
  clientY,
  currentTarget,
  target,
}: MouseEvent<HTMLDialogElement>) => {
  const { bottom, left, right, top } = currentTarget.getBoundingClientRect()
  return (
    target === currentTarget &&
    (clientX < left || clientX > right || clientY < top || clientY > bottom)
  )
}

const reveal = (message?: Element | null) =>
  message?.scrollIntoView({ block: 'nearest' })

/**
 * Dialog that is open while it is mounted. Esc, X, and `useCloseModal` close it. So does a
 * press outside, which is easily one by mistake and asks first if a `ModalGuard` says that
 * something would be lost.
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
  stays = false,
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
  /**
   * A press outside does not close it: that would be an answer, or stop something that is on
   * its way.
   */
  stays?: boolean
  /** For the columns of a table. */
  table?: boolean
  title: string
  /** Room for two columns. The whole screen on mobile. */
  wide?: boolean
}) {
  const dialog = useRef<HTMLDialogElement>(null)
  const content = useRef<HTMLDivElement>(null)
  const askRef = useRef<(() => void) | null>(null)
  const pressedRef = useRef(false)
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
    const opener = document.activeElement
    element?.showModal()
    const field = element?.querySelector<HTMLElement>(FIELDS)
    // On a touch screen that would bring up the choices or the keyboard. They would cover
    // the title, and what people should read first in an alert.
    const covers =
      field?.tagName === 'SELECT' || element?.matches('[role=alertdialog]')
    if (!covers || hovers()) field?.focus()
    return () => {
      element?.close()
      // Of two that go at once, such as with the question before leaving, neither gives it back.
      requestAnimationFrame(() => {
        if (
          document.activeElement === document.body &&
          opener instanceof HTMLElement &&
          opener.isConnected
        )
          opener.focus()
      })
    }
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
      onClick={(event: MouseEvent<HTMLDialogElement>) => {
        if (!pressedRef.current || !isOutside(event)) return
        if (!locked && !stays && !closing) (askRef.current ?? close)()
      }}
      // Browsers close it at once if someone presses Esc again.
      onClose={({ currentTarget }: React.SyntheticEvent<HTMLDialogElement>) => {
        if (!currentTarget.isConnected || currentTarget.open) return
        if (locked) currentTarget.showModal()
        else onClose()
      }}
      // Neither a text that is selected up to the outside nor a list that closes is a press.
      onPointerDown={(event: PointerEvent<HTMLDialogElement>) => {
        pressedRef.current =
          isOutside(event) &&
          !event.currentTarget.querySelector('[aria-expanded=true]')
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
          <OutsideContext value={askRef}>
            <ClosingContext value={closing}>{children}</ClosingContext>
          </OutsideContext>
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
 * Asks before a press outside, going back, or closing the tab throws away what is in a modal.
 * Esc, X, and the button that cancels do not ask. `ModalForm` has it already. Figma: 10:13012.
 */
export function ModalGuard({
  changed,
  pageAsks = false,
  text,
}: {
  /** Whether there is something to lose. */
  changed: boolean
  /** The page around it asks before going back already. */
  pageAsks?: boolean
  /** Where that is something else than edits. */
  text?: LeaveText
}) {
  const close = useCloseModal()
  const closing = useContext(ClosingContext)
  const askRef = useContext(OutsideContext)
  const [asking, setAsking] = useState(false)
  useEffect(() => {
    if (!changed) return
    askRef.current = () => setAsking(true)
    return () => {
      askRef.current = null
    }
  }, [askRef, changed])

  if (!changed || closing) return null
  return (
    <>
      {!pageAsks && <LeaveGuard text={text} />}
      {asking && (
        <LeaveDialog
          onLeave={close}
          onStay={() => setAsking(false)}
          text={text}
        />
      )}
    </>
  )
}

/** A form with a `ModalBody` and `ModalActions` in it. */
export function ModalForm({
  changed,
  children,
  leaveText,
  onSubmit,
  pageAsks,
}: {
  /**
   * Whether people have written something that is not saved. Always false where they only look
   * for something, choose, or confirm.
   */
  changed: boolean
  children: ReactNode
  /** Where something else than edits of the page would be lost. */
  leaveText?: LeaveText
  onSubmit: (event: FormEvent) => void
  /** The page around it asks before going back already. */
  pageAsks?: boolean
}) {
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
      <ModalGuard changed={changed} pageAsks={pageAsks} text={leaveText} />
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
      styleVars={{ buttonHeight: '44px' }}
    >
      {children}
    </Flex>
  )
}
