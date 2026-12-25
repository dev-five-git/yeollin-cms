'use client'

import { Box, Button, Flex, keyframes, VStack } from '@devup-ui/react'
import {
  Fragment,
  type KeyboardEvent,
  type ReactNode,
  useEffect,
  useRef,
  useState,
} from 'react'

import { ActionLabel, ActionSheet, type SheetAction } from './ActionSheet'

/** What the button needs that opens the menu. */
export interface MenuTrigger {
  'aria-expanded': boolean
  'aria-haspopup': 'menu'
  id: string
  onClick: () => void
}

interface Place {
  bottom?: number
  right: number
  top?: number
}

const appear = keyframes({
  from: { opacity: 0, transform: 'translateY(-4px)' },
})
const vanish = keyframes({ to: { opacity: 0, transform: 'translateY(-4px)' } })

const GAP = 4
const EDGE = 16
/** Below this width the actions come up in a sheet. */
const DESKTOP = '(min-width: 640px)'

/**
 * Actions behind one button: a list next to it, or a sheet on mobile.
 * Figma: 10:14966 and 124:169045.
 */
export function ActionMenu({
  actions,
  children,
  id,
  label,
  large = true,
  mobileActions = actions,
  width = 184,
}: {
  actions: SheetAction[]
  children: (trigger: MenuTrigger) => ReactNode
  id: string
  /** What the actions apply to. */
  label: string
  /** For icons of 20px. The others have 16px. */
  large?: boolean
  /** If there are more on mobile, where rows show less. */
  mobileActions?: SheetAction[]
  /** In pixels. */
  width?: number
}) {
  const menu = useRef<HTMLDivElement>(null)
  const [place, setPlace] = useState<Place | null>(null)
  const [closing, setClosing] = useState(false)
  const [sheet, setSheet] = useState(false)

  const options = () => [
    ...(menu.current?.querySelectorAll<HTMLElement>('[role=menuitem]') ?? []),
  ]

  const opened = place !== null && !closing
  /** It leaves the page once it has faded. */
  const close = () => setClosing(true)

  const open = () => {
    if (!window.matchMedia(DESKTOP).matches) return setSheet(true)
    if (opened) return close()
    const box = document.getElementById(id)?.getBoundingClientRect()
    if (!box) return
    const groups = actions.filter((action) => action.separated).length
    const notes = actions.filter((action) => action.note).length
    const height = actions.length * 40 + groups * 9 + notes * 38 + 18
    const right = document.documentElement.clientWidth - box.right
    setClosing(false)
    // Above the button where there is no room below.
    setPlace(
      box.bottom + GAP + height + EDGE > window.innerHeight && box.top > height
        ? { bottom: window.innerHeight - box.top + GAP, right }
        : { right, top: box.bottom + GAP },
    )
  }

  useEffect(() => {
    if (!opened) return
    options()[0]?.focus({ preventScroll: true })
    const dismiss = (event: PointerEvent) => {
      const target = event.target as Element
      if (!menu.current?.contains(target) && !target.closest(`#${id}`)) close()
    }
    // Nothing in the menu has the focus if nobody can choose any of it.
    const leave = ({ key }: globalThis.KeyboardEvent) => {
      if (key === 'Escape' && !menu.current?.contains(document.activeElement)) {
        close()
      }
    }
    document.addEventListener('keydown', leave)
    document.addEventListener('pointerdown', dismiss)
    // It does not move with the page.
    window.addEventListener('scroll', close, true)
    window.addEventListener('resize', close)
    return () => {
      document.removeEventListener('keydown', leave)
      document.removeEventListener('pointerdown', dismiss)
      window.removeEventListener('scroll', close, true)
      window.removeEventListener('resize', close)
    }
  }, [id, opened])

  const back = () => {
    close()
    document.getElementById(id)?.focus()
  }

  const handleKey = (event: KeyboardEvent<HTMLDivElement>) => {
    const all = options()
    const index = all.indexOf(document.activeElement as HTMLElement)
    const next = {
      ArrowDown: (index + 1) % all.length,
      ArrowUp: (index - 1 + all.length) % all.length,
      End: all.length - 1,
      Home: 0,
    }[event.key]
    if (next !== undefined) {
      event.preventDefault()
      all[next]?.focus()
    } else if (event.key === 'Escape') {
      event.preventDefault()
      back()
    } else if (event.key === 'Tab') {
      close()
    }
  }

  return (
    <>
      {children({
        'aria-expanded': opened || sheet,
        'aria-haspopup': 'menu',
        id,
        onClick: open,
      })}
      {place && (
        <VStack
          ref={menu}
          _motionReduce={{ animationDuration: '1ms' }}
          animation={
            closing ? `${vanish} 150ms ease forwards` : `${appear} 150ms ease`
          }
          aria-label={label}
          bg="$containerBackground"
          border="solid 1px $border"
          borderRadius="12px"
          boxShadow="0 4px 16px $shadow"
          onAnimationEnd={() => {
            if (closing) setPlace(null)
          }}
          onKeyDown={handleKey}
          p="8px"
          pointerEvents={closing ? 'none' : 'auto'}
          pos="fixed"
          role="menu"
          style={{ ...place, width }}
          zIndex={20}
        >
          {actions.map((action) => (
            <Fragment key={action.label}>
              {action.separated && (
                <Box bg="$borderLight" flexShrink={0} h="1px" my="4px" />
              )}
              <Button
                _disabled={{ color: '$gray400', cursor: 'not-allowed' }}
                _focusVisible={{
                  boxShadow: 'inset 0 0 0 2px $primary',
                  outline: 'none',
                }}
                _hover={{ bg: '$gray100' }}
                alignItems={action.note ? 'flex-start' : 'center'}
                bg="transparent"
                border="none"
                borderRadius="8px"
                color={action.danger ? '$error' : '$text'}
                cursor="pointer"
                disabled={action.disabled}
                display="flex"
                flexShrink={0}
                gap={large ? '12px' : '8px'}
                minH="40px"
                onClick={() => {
                  back()
                  action.onSelect()
                }}
                px="12px"
                py={action.note ? '8px' : '0'}
                role="menuitem"
                tabIndex={-1}
                textAlign="left"
                type="button"
              >
                <Flex
                  aria-hidden="true"
                  color={large && !action.danger ? '$caption' : undefined}
                  flexShrink={0}
                >
                  {action.icon}
                </Flex>
                <ActionLabel {...action} />
              </Button>
            </Fragment>
          ))}
        </VStack>
      )}
      <ActionSheet
        actions={mobileActions}
        label={label}
        large={large}
        onClose={() => setSheet(false)}
        open={sheet}
      />
    </>
  )
}
