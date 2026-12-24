/** Cells of tables whose rows people arrange. */
export const cell = {
  borderBottom: 'solid 1px $borderLight',
  px: '16px',
  py: '8px',
  textAlign: 'left',
} as const

export const head = {
  ...cell,
  borderColor: '$border',
  color: '$text',
  typography: 'body700',
  whiteSpace: 'nowrap',
} as const

export const oneLine = {
  overflow: 'hidden',
  textOverflow: 'ellipsis',
  whiteSpace: 'nowrap',
} as const
