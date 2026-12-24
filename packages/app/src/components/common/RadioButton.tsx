import { Input } from '@devup-ui/react'
import type { ComponentProps } from 'react'

/** The round part of a radio. Name it with a label. Figma: Radio (10:4033). */
export function RadioButton(
  props: Pick<
    ComponentProps<'input'>,
    'aria-label' | 'checked' | 'name' | 'onChange' | 'value'
  >,
) {
  return (
    <Input
      {...props}
      _checked={{ border: 'solid 6px $primary' }}
      _focusVisible={{
        boxShadow: '0 0 0 2px $containerBackground, 0 0 0 4px $primary',
        outline: 'none',
      }}
      _hover={{ borderColor: '$primary' }}
      appearance="none"
      bg="$containerBackground"
      border="solid 1px $caption"
      borderRadius="50%"
      boxSize="20px"
      cursor="pointer"
      flexShrink={0}
      m="0"
      type="radio"
    />
  )
}
