'use client'

import { Box, Flex, Text, VStack } from '@devup-ui/react'
import { ArrowRightIcon } from '@phosphor-icons/react/dist/ssr/ArrowRight'
import { DotsThreeVerticalIcon } from '@phosphor-icons/react/dist/ssr/DotsThreeVertical'
import { PencilSimpleIcon } from '@phosphor-icons/react/dist/ssr/PencilSimple'
import { TrashIcon } from '@phosphor-icons/react/dist/ssr/Trash'

import { ActionMenu } from '@/components/common/ActionMenu'
import { IconButton } from '@/components/common/IconButton'
import { Skeleton } from '@/components/common/Skeleton'
import { Switch } from '@/components/common/Switch'

import type { Redirect } from './api'
import type { RedirectsText } from './redirects-text'

const cell = {
  borderBottom: 'solid 1px $borderLight',
  px: '16px',
  py: '8px',
  textAlign: 'left',
} as const

const head = {
  ...cell,
  borderColor: '$border',
  color: '$text',
  typography: 'body700',
} as const

const oneLine = {
  overflow: 'hidden',
  textOverflow: 'ellipsis',
  whiteSpace: 'nowrap',
} as const

const LOADING_ROWS = [0, 1, 2]

/** A table, or cards on mobile. Figma: 10:39284 and 124:185568. */
export function RedirectRows({
  onDelete,
  onEdit,
  onUse,
  rows,
  text,
}: {
  onDelete: (redirect: Redirect) => void
  onEdit: (redirect: Redirect) => void
  onUse: (redirect: Redirect, enabled: boolean) => void
  /** Nothing while they load. */
  rows?: Redirect[]
  text: RedirectsText
}) {
  const menu = (redirect: Redirect, place: 'card' | 'row') => {
    const label = text.menuOf(redirect.sourcePath)
    return (
      <ActionMenu
        actions={[
          {
            icon: <PencilSimpleIcon size={20} />,
            label: text.edit,
            onSelect: () => onEdit(redirect),
          },
          {
            icon: <TrashIcon size={20} />,
            label: text.delete,
            onSelect: () => onDelete(redirect),
          },
        ]}
        id={`redirect-${place}-${redirect.id}`}
        label={label}
      >
        {(trigger) => (
          <IconButton {...trigger} aria-label={label}>
            <DotsThreeVerticalIcon aria-hidden="true" size={20} />
          </IconButton>
        )}
      </ActionMenu>
    )
  }
  const use = (redirect: Redirect, words?: string) => (
    <Switch
      checked={redirect.enabled}
      label={text.useOf(redirect.sourcePath)}
      onChange={(enabled) => onUse(redirect, enabled)}
    >
      {words}
    </Switch>
  )

  return (
    <>
      <Box
        bg="$containerBackground"
        border="solid 1px $borderLight"
        borderRadius="12px"
        display={['none', 'block']}
        overflow="hidden"
      >
        <Box
          aria-label={text.title}
          as="table"
          borderCollapse="collapse"
          selectors={{ '& tbody tr:last-child td': { borderBottom: 0 } }}
          tableLayout="fixed"
          w="100%"
        >
          <thead>
            <Box as="tr" bg="$gray100" h="48px">
              <Box {...head} as="th" scope="col">
                {text.columns.from}
              </Box>
              <Box {...head} aria-hidden="true" as="td" w="48px" />
              <Box {...head} as="th" scope="col">
                {text.columns.to}
              </Box>
              <Box {...head} as="th" scope="col" w="100px">
                {text.columns.use}
              </Box>
              <Box
                {...head}
                aria-label={text.actions}
                as="th"
                scope="col"
                w="64px"
              />
            </Box>
          </thead>
          <tbody>
            {!rows &&
              LOADING_ROWS.map((row) => (
                <Box key={row} as="tr" h="57px">
                  <Box {...cell} as="td" colSpan={5}>
                    <Skeleton height="12px" width="320px" />
                  </Box>
                </Box>
              ))}
            {rows?.map((redirect) => (
              <Box key={redirect.id} as="tr" h="57px">
                <Box
                  {...cell}
                  {...oneLine}
                  as="td"
                  color="$text"
                  title={redirect.sourcePath}
                  typography="body"
                >
                  {redirect.sourcePath}
                </Box>
                <Box {...cell} aria-hidden="true" as="td">
                  <Flex color="$caption">
                    <ArrowRightIcon size={16} />
                  </Flex>
                </Box>
                <Box
                  {...cell}
                  {...oneLine}
                  as="td"
                  color="$text"
                  title={redirect.destinationPath}
                  typography="body"
                >
                  {redirect.destinationPath}
                </Box>
                <Box {...cell} as="td">
                  {use(redirect)}
                </Box>
                <Box {...cell} as="td">
                  {menu(redirect, 'row')}
                </Box>
              </Box>
            ))}
          </tbody>
        </Box>
      </Box>

      <VStack
        as="ul"
        display={['flex', 'none']}
        gap="8px"
        listStyle="none"
        m="0"
        p="0"
      >
        {!rows &&
          LOADING_ROWS.map((row) => (
            <Box key={row} as="li" h="110px">
              <Skeleton height="100%" width="100%" />
            </Box>
          ))}
        {rows?.map((redirect) => (
          <Flex
            key={redirect.id}
            as="li"
            bg="$containerBackground"
            border="solid 1px $borderLight"
            borderRadius="12px"
            gap="12px"
            p="16px"
          >
            <VStack flex="1" gap="6px" minW="0">
              <Text
                {...oneLine}
                color="$title"
                title={redirect.sourcePath}
                typography="body600"
              >
                {redirect.sourcePath}
              </Text>
              <Text
                color="$caption"
                overflowWrap="anywhere"
                typography="caption"
              >
                {redirect.destinationPath}
              </Text>
              {use(redirect, redirect.enabled ? text.on : text.off)}
            </VStack>
            {menu(redirect, 'card')}
          </Flex>
        ))}
      </VStack>
    </>
  )
}
