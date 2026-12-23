import { Text } from '@devup-ui/react'
import type { ReactNode } from 'react'

/** What a dialog reads out together with its title. */
export function EditDescription({
  children,
  id,
}: {
  children: ReactNode
  id: string
}) {
  return (
    <Text
      color="$text"
      id={id}
      overflowWrap="anywhere"
      typography="body"
      wordBreak="keep-all"
    >
      {children}
    </Text>
  )
}
