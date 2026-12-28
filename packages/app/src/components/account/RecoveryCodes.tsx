'use client'

import { Flex, Text } from '@devup-ui/react'
import { CopyIcon } from '@phosphor-icons/react/dist/ssr/Copy'
import { DownloadSimpleIcon } from '@phosphor-icons/react/dist/ssr/DownloadSimple'
import { useState } from 'react'
import { flushSync } from 'react-dom'

import { Alert } from '@/components/common/Alert'
import { Button } from '@/components/common/Button'
import { Card } from '@/components/common/Card'
import { LeaveGuard } from '@/components/common/LeaveGuard'
import { copyText } from '@/lib/clipboard'
import { saveFile } from '@/lib/save-file'

import type { TwoStepText } from './account-text'

/** Shows the codes for the only time, and asks before someone leaves without them. Figma:
 * 367:138023. */
export function RecoveryCodes({
  codes,
  framed = true,
  onDone,
  text,
}: {
  codes: string[]
  /** Has a card of its own. Otherwise it is part of a narrower one. */
  framed?: boolean
  onDone: () => void
  text: TwoStepText
}) {
  const list = codes.join('\n')
  const [finished, setFinished] = useState(false)
  const finish = () => {
    // What comes next may load another page, and nobody has to be asked anymore.
    flushSync(() => setFinished(true))
    onDone()
  }
  const content = (
    <>
      {!finished && <LeaveGuard text={text.recovery.leaving} />}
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
            w={['calc(50% - 6px)', framed ? '180px' : 'calc(50% - 6px)']}
          >
            {code}
          </Text>
        ))}
      </Flex>
      <Flex flexWrap="wrap" gap="12px">
        <Flex
          flex="1"
          gap="12px"
          minW={[framed ? '100%' : 'max-content', '0']}
          selectors={{
            '& > button': { flex: [framed ? '1' : '0 0 auto', '0 0 auto'] },
          }}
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
            onClick={() =>
              saveFile(
                new Blob([`${list}\n`], { type: 'text/plain' }),
                text.recovery.file,
              )
            }
            variant="secondary"
          >
            {text.recovery.download}
          </Button>
        </Flex>
        <Flex
          flexShrink={0}
          ml="auto"
          selectors={{ '& > button': { flex: '1' } }}
          w={[framed ? '100%' : 'auto', 'auto']}
        >
          <Button onClick={finish}>{text.recovery.finish}</Button>
        </Flex>
      </Flex>
    </>
  )
  if (framed) return <Card title={text.recovery.title}>{content}</Card>
  return (
    <>
      <Text as="h2" color="$title" m="0" typography="h3">
        {text.recovery.title}
      </Text>
      {content}
    </>
  )
}
