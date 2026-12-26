'use client'

import { Box, Flex, Text, VStack } from '@devup-ui/react'
import { keepPreviousData, useQuery } from '@tanstack/react-query'
import { useRef, useState } from 'react'

import { Button } from '@/components/common/Button'
import {
  Modal,
  ModalActions,
  ModalBody,
  useCloseModal,
} from '@/components/common/Modal'
import { ListPages } from '@/components/list/ListPages'
import { cell, head } from '@/components/list/table'
import { goneAccount } from '@/lib/content-edit'
import { useVisit } from '@/lib/leave'
import { useLocale } from '@/lib/locale'

import { versionAddress, versionsQuery } from './api'
import { Period } from './Period'
import type { PoliciesText } from './policies-text'

const PAGE_SIZE = 10

/** Every version before another one. Figma: 23:56435. */
export function VersionsDialog({
  before,
  kind,
  onClose,
  text,
}: {
  before: number
  kind: string
  onClose: () => void
  text: PoliciesText
}) {
  const visit = useVisit()
  const next = useRef<string>(undefined)
  return (
    <Modal
      onClose={() => {
        onClose()
        // Only now, as leaving may bring up a question of its own.
        if (next.current) visit(versionAddress(next.current))
      }}
      table
      title={text.earlier}
    >
      <Versions
        before={before}
        kind={kind}
        onSee={(id) => {
          next.current = id
        }}
        text={text}
      />
    </Modal>
  )
}

function Versions({
  before,
  kind,
  onSee,
  text,
}: {
  before: number
  kind: string
  onSee: (id: string) => void
  text: PoliciesText
}) {
  const close = useCloseModal()
  const locale = useLocale()
  const [page, setPage] = useState(1)
  const { data } = useQuery({
    ...versionsQuery(kind, before, page, PAGE_SIZE),
    placeholderData: keepPreviousData,
  })
  const { columns } = text
  const see = (id: string) => (
    <Button
      onClick={() => {
        onSee(id)
        close()
      }}
      size="sm"
      variant="secondary"
    >
      {text.see}
    </Button>
  )
  return (
    <>
      <ModalBody>
        <Text
          color="$caption"
          display={['block', 'none']}
          textAlign="right"
          typography="caption"
        >
          {text.total(data?.total ?? 0)}
        </Text>
        <VStack
          as="ul"
          display={['flex', 'none']}
          gap="8px"
          listStyle="none"
          m="0"
          p="0"
        >
          {data?.versions.map((version) => (
            <VStack
              key={version.id}
              as="li"
              bg="$containerBackground"
              border="solid 1px $borderLight"
              borderRadius="12px"
              gap="6px"
              p="16px"
            >
              <Text color="$title" typography="body600">
                {`v${version.number}`}
              </Text>
              <Text color="$caption" typography="caption">
                <Period text={text} version={version} />
                {` · ${columns.author} ${version.author || goneAccount(locale)}`}
              </Text>
              <Flex pt="4px">{see(version.id)}</Flex>
            </VStack>
          ))}
        </VStack>
        <Box
          bg="$containerBackground"
          border="solid 1px $borderLight"
          borderRadius="12px"
          display={['none', 'block']}
          overflow="hidden"
        >
          <Box
            aria-label={text.earlier}
            as="table"
            borderCollapse="collapse"
            selectors={{ '& tbody tr:last-child > *': { borderBottom: 0 } }}
            tableLayout="fixed"
            w="100%"
          >
            <thead>
              <Box as="tr" bg="$gray100" h="48px">
                <Box {...head} as="th" scope="col" w="72px">
                  {columns.version}
                </Box>
                <Box {...head} as="th" scope="col">
                  {columns.period}
                </Box>
                <Box {...head} as="th" scope="col" w="112px">
                  {columns.author}
                </Box>
                <Box
                  {...head}
                  aria-label={text.actions}
                  as="th"
                  scope="col"
                  w="88px"
                />
              </Box>
            </thead>
            <tbody>
              {data?.versions.map((version) => (
                <Box key={version.id} as="tr" h="52px">
                  <Box
                    {...cell}
                    as="th"
                    color="$title"
                    scope="row"
                    typography="body600"
                  >
                    {`v${version.number}`}
                  </Box>
                  <Box {...cell} as="td" color="$text" typography="body">
                    <Period text={text} version={version} />
                  </Box>
                  <Box
                    {...cell}
                    as="td"
                    color="$text"
                    overflowWrap="anywhere"
                    typography="body"
                  >
                    {version.author || goneAccount(locale)}
                  </Box>
                  <Box {...cell} as="td">
                    <Flex>{see(version.id)}</Flex>
                  </Box>
                </Box>
              ))}
            </tbody>
          </Box>
        </Box>
        <ListPages
          onChange={setPage}
          page={page}
          pageSize={PAGE_SIZE}
          total={data?.total ?? 0}
          totalText={text.total(data?.total ?? 0)}
        />
      </ModalBody>
      <ModalActions>
        <Button onClick={close} variant="secondary">
          {text.close}
        </Button>
      </ModalActions>
    </>
  )
}
