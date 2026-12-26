'use client'

import { Box, Button as Plain, Flex, Text, VStack } from '@devup-ui/react'
import { DotsThreeVerticalIcon } from '@phosphor-icons/react/dist/ssr/DotsThreeVertical'
import { PencilSimpleIcon } from '@phosphor-icons/react/dist/ssr/PencilSimple'
import { TrashIcon } from '@phosphor-icons/react/dist/ssr/Trash'
import type { MouseEvent } from 'react'

import { ActionMenu } from '@/components/common/ActionMenu'
import { Badge, TintedGround } from '@/components/common/Badge'
import { IconButton } from '@/components/common/IconButton'
import { Skeleton } from '@/components/common/Skeleton'
import { Switch } from '@/components/common/Switch'
import { pressTitle } from '@/lib/press-title'

import type { Webhook } from './api'
import { latestWords, TONES } from './delivery-words'
import { EventTags } from './EventTags'
import type { WebhooksText } from './webhooks-text'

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

const LOADING_ROWS = [0, 1]

/** A table, or cards on mobile. Figma: 10:40758 and 124:187336. */
export function WebhookRows({
  onDelete,
  onEdit,
  onSelect,
  onUse,
  rows,
  selected,
  text,
}: {
  onDelete: (webhook: Webhook) => void
  onEdit: (webhook: Webhook) => void
  /** Shows its deliveries below. */
  onSelect: (webhook: Webhook) => void
  onUse: (webhook: Webhook, enabled: boolean) => void
  /** Nothing while they load. */
  rows?: Webhook[]
  selected?: string
  text: WebhooksText
}) {
  const menu = (webhook: Webhook, place: 'card' | 'row') => {
    const label = text.menuOf(webhook.name)
    return (
      <ActionMenu
        actions={[
          {
            icon: <PencilSimpleIcon size={20} />,
            label: text.edit,
            onSelect: () => onEdit(webhook),
          },
          {
            danger: true,
            icon: <TrashIcon size={20} />,
            label: text.delete,
            onSelect: () => onDelete(webhook),
          },
        ]}
        id={`webhook-${place}-${webhook.id}`}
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
  const latest = ({ latestDelivery: delivery }: Webhook) =>
    delivery && (
      <Badge tone={TONES[delivery.status]}>{latestWords(delivery, text)}</Badge>
    )
  const use = (webhook: Webhook, words?: string) => (
    <Switch
      checked={webhook.enabled}
      label={text.useOf(webhook.name)}
      onChange={(enabled) => onUse(webhook, enabled)}
    >
      {words}
    </Switch>
  )
  const name = (webhook: Webhook) => (
    <Plain
      _focusVisible={{ boxShadow: '0 0 0 2px $primary', outline: 'none' }}
      aria-label={text.show(webhook.name)}
      aria-pressed={webhook.id === selected}
      bg="transparent"
      border="none"
      borderRadius="4px"
      color="$title"
      cursor="pointer"
      display="block"
      maxW="100%"
      onClick={() => onSelect(webhook)}
      overflow="hidden"
      overflowWrap="anywhere"
      p="0"
      textAlign="left"
      textOverflow="ellipsis"
      type="button"
      typography="body600"
      whiteSpace={['normal', 'nowrap']}
    >
      {webhook.name}
    </Plain>
  )

  return (
    <>
      <Box
        bg="$containerBackground"
        border="solid 1px $borderLight"
        borderRadius="12px"
        display={['none', 'block']}
        overflowX="auto"
      >
        <Box
          aria-label={text.title}
          as="table"
          borderCollapse="collapse"
          minW="700px"
          selectors={{ '& tbody tr:last-child td': { borderBottom: 0 } }}
          tableLayout="fixed"
          w="100%"
        >
          <thead>
            <Box as="tr" bg="$gray100" h="48px">
              <Box {...head} as="th" scope="col">
                {text.columns.name}
              </Box>
              <Box
                {...head}
                as="th"
                scope="col"
                w={['220px', null, null, '280px']}
              >
                {text.columns.events}
              </Box>
              <Box
                {...head}
                as="th"
                scope="col"
                w={['160px', null, null, '180px']}
              >
                {text.columns.latest}
              </Box>
              <Box
                {...head}
                as="th"
                scope="col"
                w={['76px', null, null, '100px']}
              >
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
                <Box key={row} as="tr" h="65px">
                  <Box {...cell} as="td" colSpan={5}>
                    <Skeleton height="12px" width="320px" />
                  </Box>
                </Box>
              ))}
            {rows?.map((webhook) => (
              <Box
                key={webhook.id}
                _hover={{
                  bg: webhook.id === selected ? '$primaryBg' : '$gray100',
                }}
                as="tr"
                bg={webhook.id === selected ? '$primaryBg' : 'transparent'}
                cursor="pointer"
                h="65px"
                onClick={(event: MouseEvent<HTMLElement>) => {
                  const target = event.target as Element
                  // The menu is not inside the row on the page.
                  if (
                    event.currentTarget.contains(target) &&
                    !target.closest('button,input,label,[role]')
                  ) {
                    onSelect(webhook)
                  }
                }}
              >
                <Box {...cell} as="td">
                  <VStack gap="2px">
                    {name(webhook)}
                    <Text
                      color="$caption"
                      overflow="hidden"
                      textOverflow="ellipsis"
                      typography="caption"
                      whiteSpace="nowrap"
                    >
                      {webhook.address}
                    </Text>
                  </VStack>
                </Box>
                <Box {...cell} as="td">
                  <EventTags names={webhook.eventNames} text={text} />
                </Box>
                <Box {...cell} as="td">
                  <TintedGround tinted={webhook.id === selected}>
                    <Flex>{latest(webhook)}</Flex>
                  </TintedGround>
                </Box>
                <Box {...cell} as="td">
                  {use(webhook)}
                </Box>
                <Box {...cell} as="td">
                  {menu(webhook, 'row')}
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
            <Box key={row} as="li" h="134px">
              <Skeleton height="100%" width="100%" />
            </Box>
          ))}
        {rows?.map((webhook) => (
          <Flex
            key={webhook.id}
            as="li"
            bg="$containerBackground"
            border="solid 1px $borderLight"
            borderRadius="12px"
            cursor="pointer"
            gap="12px"
            onClick={pressTitle}
            p="16px"
          >
            <VStack flex="1" gap="6px" minW="0">
              {name(webhook)}
              <Text
                color="$caption"
                overflowWrap="anywhere"
                typography="caption"
              >
                {webhook.address}
              </Text>
              <EventTags names={webhook.eventNames} text={text} />
              <Flex
                alignItems="center"
                columnGap="10px"
                flexWrap="wrap"
                rowGap="6px"
              >
                {latest(webhook)}
                {use(webhook, webhook.enabled ? text.on : text.off)}
              </Flex>
            </VStack>
            {menu(webhook, 'card')}
          </Flex>
        ))}
      </VStack>
    </>
  )
}
