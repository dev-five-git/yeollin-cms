import { Box } from '@devup-ui/react'
import type { ReactNode } from 'react'

/** How formatted text looks, while someone writes it and where it is only read. */
export function Blocks({
  children,
  writing = false,
  low = false,
  tall = false,
}: {
  children: ReactNode
  /** Leaves room to click into. */
  writing?: boolean
  /** For texts of a few lines. */
  low?: boolean
  /** For texts that are longer than usual. */
  tall?: boolean
}) {
  return (
    <Box
      color="$text"
      selectors={{
        '& .ProseMirror': {
          minHeight: writing ? (low ? '200px' : tall ? '360px' : '320px') : '0',
          outline: 'none',
          overflowWrap: 'anywhere',
          padding: writing ? '20px 24px 24px' : '0',
        },
        // The class twice, to win over the margins of the blocks below.
        '& .ProseMirror.ProseMirror > * + *': { marginTop: '12px' },
        // The break that stands in for a text. One that someone wrote has text around it, which
        // `only-child` does not count.
        '& .ProseMirror:has(> p:only-child > .ProseMirror-trailingBreak:only-child)::before':
          {
            color: '$caption',
            content: 'attr(data-placeholder)',
            float: 'left',
            height: '0',
            pointerEvents: 'none',
            whiteSpace: 'pre-line',
          },
        '& .ProseMirror a': {
          color: '$link',
          textDecoration: 'underline',
        },
        '& .ProseMirror blockquote': {
          borderLeft: 'solid 3px $border',
          margin: '0',
          paddingLeft: '16px',
        },
        '& .ProseMirror h2': {
          color: '$title',
          fontSize: '22px',
          fontWeight: '700',
          lineHeight: '32px',
          margin: '0',
        },
        '& .ProseMirror h3': {
          color: '$title',
          fontSize: '18px',
          fontWeight: '700',
          lineHeight: '28px',
          margin: '0',
        },
        '& .ProseMirror img': {
          borderRadius: '8px',
          display: 'block',
          maxWidth: '100%',
        },
        '& .ProseMirror img.ProseMirror-selectednode, & .ProseMirror [data-absent].ProseMirror-selectednode':
          {
            outline: 'solid 2px $primary',
          },
        '& .ProseMirror p': { margin: '0' },
        '& .ProseMirror .tableWrapper': { overflowX: 'auto' },
        '& .ProseMirror table': {
          borderCollapse: 'collapse',
          minWidth: '100%',
        },
        '& .ProseMirror td, & .ProseMirror th': {
          border: 'solid 1px $border',
          minWidth: '80px',
          padding: '8px 12px',
          textAlign: 'left',
          verticalAlign: 'top',
        },
        '& .ProseMirror th': { background: '$gray100', fontWeight: '600' },
        '& .ProseMirror ul, & .ProseMirror ol': {
          margin: '0',
          paddingLeft: '24px',
        },
      }}
      typography="body"
    >
      {children}
    </Box>
  )
}
