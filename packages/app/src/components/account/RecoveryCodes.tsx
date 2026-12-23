'use client'

import { Flex, Text } from '@devup-ui/react'
import { CopyIcon } from '@phosphor-icons/react/dist/ssr/Copy'
import { DownloadSimpleIcon } from '@phosphor-icons/react/dist/ssr/DownloadSimple'

import { Alert } from '@/components/common/Alert'
import { Button } from '@/components/common/Button'
import { Card } from '@/components/common/Card'
import { copyText } from '@/lib/clipboard'

import type { TwoStepText } from './account-text'

function download(name: string, content: string) {
  const url = URL.createObjectURL(new Blob([content], { type: 'text/plain' }))
  const link = document.createElement('a')
  link.href = url
  link.download = name
  link.click()
  URL.revokeObjectURL(url)
}

export function RecoveryCodes({
  codes,
  onDone,
  text,
}: {
  codes: string[]
  onDone: () => void
  text: TwoStepText
}) {
  const list = codes.join('\n')

  return (
    <Card title={text.recovery.title}>
      <Alert
        description={text.recovery.description}
        title={text.recovery.once}
        tone="warning"
      />
      <Flex
        as="ul"
        bg="$gray100"
        borderRadius="8px"
        columnGap="12px"
        flexWrap="wrap"
        listStyle="none"
        m="0"
        p="16px"
        rowGap="12px"
      >
        {codes.map((code) => (
          <Text
            key={code}
            as="li"
            bg="$containerBackground"
            borderRadius="6px"
            color="$title"
            px="12px"
            py="6px"
            typography="body600"
            w={['calc(50% - 6px)', '180px']}
          >
            {code}
          </Text>
        ))}
      </Flex>
      <Flex flexWrap="wrap" gap="12px">
        <Flex
          flex="1"
          gap="12px"
          minW={['100%', '0']}
          selectors={{ '& > button': { flex: ['1', '0 0 auto'] } }}
        >
          <Button
            icon={
              <Flex color="$caption">
                <CopyIcon aria-hidden="true" size={20} />
              </Flex>
            }
            onClick={() =>
              copyText(list, text.recovery.copied, text.copyFailed)
            }
            variant="secondary"
          >
            {text.recovery.copy}
          </Button>
          <Button
            icon={
              <Flex color="$caption">
                <DownloadSimpleIcon aria-hidden="true" size={20} />
              </Flex>
            }
            onClick={() => download(text.recovery.file, `${list}\n`)}
            variant="secondary"
          >
            {text.recovery.download}
          </Button>
        </Flex>
        <Flex
          flexShrink={0}
          selectors={{ '& > button': { flex: '1' } }}
          w={['100%', 'auto']}
        >
          <Button onClick={onDone}>{text.recovery.finish}</Button>
        </Flex>
      </Flex>
    </Card>
  )
}
