import { Radio } from '@devup-ui/components'
import { css } from '@devup-ui/react'
import type { ComponentProps } from 'react'

/** A radio, with its name beside it or as a label. Figma: Radio (10:4033). */
export function RadioButton({
  children,
  ...props
}: Pick<
  ComponentProps<'input'>,
  'aria-label' | 'checked' | 'disabled' | 'name' | 'onChange' | 'value'
> & { children?: string }) {
  return (
    <Radio
      {...props}
      classNames={{
        label: children
          ? css({ fontSize: '15px', lineHeight: '24px' })
          : css({ display: 'none' }),
      }}
      colors={{
        bg: 'var(--containerBackground)',
        border: 'var(--caption)',
        disabledBg: 'var(--gray100)',
        disabledColor: 'var(--gray400)',
        hoverBg: 'var(--containerBackground)',
        hoverBorder: 'var(--primary)',
      }}
    >
      {children}
    </Radio>
  )
}
