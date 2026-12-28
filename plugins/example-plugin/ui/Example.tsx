'use client'

import { Text } from '@devup-ui/react'

import { Card } from '@/components/common/Card'
import { PageBody } from '@/components/layout/PageBody'
import { useLocale } from '@/lib/locale'

import { exampleText } from './example-text'

/** The least that a page has. */
export function Example() {
  const { title, welcome } = exampleText(useLocale())
  return (
    <PageBody title={title}>
      <Card title={welcome.title}>
        <Text color="$text" typography="body" wordBreak="keep-all">
          {welcome.text}
        </Text>
      </Card>
    </PageBody>
  )
}
