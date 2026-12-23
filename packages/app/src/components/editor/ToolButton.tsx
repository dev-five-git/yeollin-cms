import { Tooltip } from '@devup-ui/components'
import { Button } from '@devup-ui/react'
import type { ReactNode } from 'react'

/** A button of the toolbar. Its name and shortcut are in the tooltip. */
export function ToolButton({
  children,
  disabled = false,
  name,
  onClick,
  pressed,
  shortcut,
}: {
  children: ReactNode
  disabled?: boolean
  name: string
  onClick: () => void
  /** The text at the cursor has this format. */
  pressed?: boolean
  shortcut?: string
}) {
  return (
    <Tooltip content={shortcut ? `${name} (${shortcut})` : name}>
      <Button
        _disabled={{ color: '$gray400', cursor: 'not-allowed' }}
        _focusVisible={{ boxShadow: '0 0 0 2px $primary', outline: 'none' }}
        _hover={{ bg: pressed ? '$primaryBgDark' : '$gray200' }}
        alignItems="center"
        aria-label={name}
        aria-pressed={pressed}
        bg={pressed ? '$primaryBg' : 'transparent'}
        border="none"
        borderRadius="8px"
        boxSize={['44px', '32px']}
        color={pressed ? '$link' : '$text'}
        cursor="pointer"
        disabled={disabled}
        display="flex"
        justifyContent="center"
        onClick={onClick}
        // Keeps the selection in the text.
        onMouseDown={(event) => event.preventDefault()}
        p="0"
        type="button"
      >
        {children}
      </Button>
    </Tooltip>
  )
}
