import { Text, VStack } from '@devup-ui/react'
import { useRouter } from 'next/navigation'

import { Button } from '@/components/common/Button'
import { usePageTitle } from '@/lib/page-title'

import { ErrorIcon } from './ErrorIcon'

/** In place of a page whose record is gone. Figma: 294:179204 and 313:187981. */
export function MissingRecord({
  listAddress,
  text,
}: {
  listAddress: string
  text: { back: string; text: string; title: string }
}) {
  const router = useRouter()
  usePageTitle(text.title)
  return (
    <VStack
      alignItems="center"
      gap="16px"
      pb={['140px', '168px']}
      pt={['140px', '152px']}
      px={['16px', '24px', '40px']}
      textAlign="center"
    >
      <ErrorIcon kind="missing" />
      <Text as="h1" color="$title" m="0" typography="h1" wordBreak="keep-all">
        {text.title}
      </Text>
      <Text color="$caption" typography="body600" wordBreak="keep-all">
        {text.text}
      </Text>
      <Button onClick={() => router.push(listAddress)}>{text.back}</Button>
    </VStack>
  )
}
