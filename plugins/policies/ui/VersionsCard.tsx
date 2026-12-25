'use client'

import { Flex, Text, VStack } from '@devup-ui/react'
import { useQuery } from '@tanstack/react-query'
import { useState } from 'react'

import { Button } from '@/components/common/Button'
import { useVisit } from '@/lib/leave'

import { versionAddress, versionsQuery } from './api'
import { Period } from './Period'
import type { PoliciesText } from './policies-text'
import { VersionsDialog } from './VersionsDialog'

const SHOWN = 3

/** The versions before the one on the screen. Figma: 10:36855. */
export function VersionsCard({
  before,
  kind,
  text,
}: {
  /** Number of the one on the screen. */
  before: number
  kind: string
  text: PoliciesText
}) {
  const visit = useVisit()
  const { data } = useQuery(versionsQuery(kind, before, 1, SHOWN))
  const [open, setOpen] = useState(false)
  if (!data?.total) return null
  return (
    <VStack
      as="section"
      bg="$containerBackground"
      border="solid 1px $borderLight"
      borderRadius="12px"
      gap="4px"
      p={['16px', '24px']}
    >
      <Text as="h2" color="$title" m="0" typography="h3">
        {text.earlier}
      </Text>
      {data.versions.map((version) => (
        <Flex key={version.id} alignItems="center" gap="12px" py="10px">
          <Text color="$title" typography="body600">
            {`v${version.number}`}
          </Text>
          <Text color="$text" flex="1" typography="body">
            <Period text={text} version={version} />
          </Text>
          <Button
            aria-label={`v${version.number} ${text.see}`}
            onClick={() => visit(versionAddress(version.id))}
            size="sm"
            variant="secondary"
          >
            {text.see}
          </Button>
        </Flex>
      ))}
      {data.total > SHOWN && (
        <Button
          fullWidth
          onClick={() => setOpen(true)}
          size="sm"
          variant="secondary"
        >
          {text.all(data.total)}
        </Button>
      )}
      {open && (
        <VersionsDialog
          before={before}
          kind={kind}
          onClose={() => setOpen(false)}
          text={text}
        />
      )}
    </VStack>
  )
}
