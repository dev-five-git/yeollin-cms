import { SegmentedControl as Segments } from '@devup-ui/components'
import { css } from '@devup-ui/react'

/** A few choices side by side, one of them picked. Figma: 10:34613. */
export function SegmentedControl<T extends string>({
  fit = false,
  label,
  onChange,
  options,
  outlined = false,
  value,
}: {
  /** For names of any length: each is as wide as its own. Goes into a `SideScroll`. */
  fit?: boolean
  label: string
  onChange: (value: T) => void
  options: { label: string; value: T }[]
  /** On the page itself, where the gray track needs an edge. */
  outlined?: boolean
  value: T
}) {
  return (
    <Segments
      aria-label={label}
      className={css({
        border: outlined ? 'solid 1px $border' : 'none',
        borderRadius: '10px',
        gridAutoColumns: fit ? 'max-content' : '1fr',
        // Scrolls where it does not fit, rather than cut its words.
        w: 'max-content',
      })}
      classNames={{
        option: css({
          // The track around it counts as well, so fingers have 44px.
          _before: { content: '""', inset: '-4px 0', pos: 'absolute' },
          fontSize: '15px',
          h: ['36px', '32px'],
          pos: 'relative',
          px: ['12px', '14px'],
          selectors: {
            'input:focus-visible + &': {
              boxShadow: 'inset 0 0 0 2px $primary',
            },
            'input:not(:checked, :disabled) + &:is(:hover, :active)': {
              color: '$text',
            },
          },
          whiteSpace: 'nowrap',
        }),
        thumb: css({ boxShadow: '0 1px 3px $shadow' }),
      }}
      colors={{
        background: 'var(--gray100)',
        hoverBackground: 'light-dark(var(--gray200), var(--gray300))',
        selectedBorder: 'var(--border)',
        selectedBackground: 'var(--containerBackground)',
        selectedText: 'var(--title)',
        text: 'var(--caption)',
      }}
      fit={fit}
      onChange={onChange}
      options={options}
      value={value}
    />
  )
}
