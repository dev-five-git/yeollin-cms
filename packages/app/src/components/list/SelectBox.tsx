import { Box, Flex, Input } from '@devup-ui/react'
import { CheckIcon } from '@phosphor-icons/react/dist/ssr/Check'
import { MinusIcon } from '@phosphor-icons/react/dist/ssr/Minus'
import type { ReactNode } from 'react'

/** Checkbox that selects rows. Figma: Checkbox. */
export function SelectBox({
  checked,
  children,
  label,
  mixed = false,
  onChange,
}: {
  checked: boolean
  /** Visible label. Without it, `label` names the box. */
  children?: ReactNode
  label: string
  /** Some of the rows are selected. */
  mixed?: boolean
  onChange: (checked: boolean) => void
}) {
  const filled = checked || mixed
  return (
    <Flex
      alignItems="center"
      as="label"
      color="$text"
      cursor="pointer"
      gap="8px"
      // Reaches 44px without moving what is around it.
      m="-12px"
      p="12px"
      pos="relative"
      typography="body"
    >
      <Input
        ref={(input: HTMLInputElement | null) => {
          if (input) input.indeterminate = mixed && !checked
        }}
        aria-label={children ? undefined : label}
        boxSize="20px"
        checked={checked}
        cursor="pointer"
        m="0"
        onChange={(event) => onChange(event.target.checked)}
        opacity="0"
        pos="absolute"
        selectors={{
          '&:focus-visible + span': {
            boxShadow: '0 0 0 2px $containerBackground, 0 0 0 4px $primary',
          },
        }}
        type="checkbox"
      />
      <Box
        alignItems="center"
        aria-hidden="true"
        as="span"
        bg={filled ? '$primary' : '$innerBg'}
        border="solid 1px"
        borderColor={filled ? '$primary' : '$caption'}
        borderRadius="4px"
        boxSize="20px"
        color="#FFF"
        display="flex"
        flexShrink={0}
        justifyContent="center"
      >
        {checked ? (
          <CheckIcon size={14} weight="bold" />
        ) : mixed ? (
          <MinusIcon size={14} weight="bold" />
        ) : null}
      </Box>
      {children}
    </Flex>
  )
}
