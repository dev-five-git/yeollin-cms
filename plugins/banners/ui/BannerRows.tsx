'use client'

import { Box, Center, css, Flex, Image, Text, VStack } from '@devup-ui/react'
import { ArrowDownIcon } from '@phosphor-icons/react/dist/ssr/ArrowDown'
import { ArrowUpIcon } from '@phosphor-icons/react/dist/ssr/ArrowUp'
import { DotsThreeVerticalIcon } from '@phosphor-icons/react/dist/ssr/DotsThreeVertical'
import { EyeIcon } from '@phosphor-icons/react/dist/ssr/Eye'
import { EyeSlashIcon } from '@phosphor-icons/react/dist/ssr/EyeSlash'
import { ImageIcon } from '@phosphor-icons/react/dist/ssr/Image'
import { TrashIcon } from '@phosphor-icons/react/dist/ssr/Trash'
import Link from 'next/link'

import { ActionMenu } from '@/components/common/ActionMenu'
import type { SheetAction } from '@/components/common/ActionSheet'
import { Badge } from '@/components/common/Badge'
import { IconButton } from '@/components/common/IconButton'
import { Skeleton } from '@/components/common/Skeleton'
import { LanguageMarks } from '@/components/content/LanguageMarks'
import { contentText } from '@/components/content/list-words'
import { OrderButtons } from '@/components/list/OrderButtons'
import { cell, head, oneLine } from '@/components/list/table'
import { imageAddress } from '@/lib/images'
import { useLocale } from '@/lib/locale'

import { type Banner, canShowAgain } from './api'
import type { BannersText } from './banners-text'

const LOADING_ROWS = [0, 1, 2]

export const SHOWING_TONES = {
  ended: 'neutral',
  planned: 'primary',
  shown: 'success',
} as const

/** A table, or cards on mobile. Figma: 10:30949 and 124:178094. */
export function BannerRows({
  addressOf,
  first,
  onDelete,
  onMove,
  onShowAgain,
  onStop,
  rows,
  sortable,
  text,
  today,
  total,
}: {
  addressOf: (banner: Banner) => string
  /** Place of the first row among all banners of the position. */
  first: number
  onDelete: (banner: Banner) => void
  onMove: (banner: Banner, by: -1 | 1) => void
  onShowAgain: (banner: Banner) => void
  onStop: (banner: Banner) => void
  /** Nothing while they load. */
  rows?: Banner[]
  /** Nobody can tell where a banner goes while others are hidden. */
  sortable: boolean
  text: BannersText
  today: string
  total: number
}) {
  const locale = useLocale()
  const words = contentText(locale, text.banner)
  // With one language there is nothing to tell apart.
  const translated = rows?.some(({ languages }) => languages.length > 1)

  const menu = (banner: Banner, place: 'card' | 'row', index: number) => {
    const label = text.menuOf(banner.name)
    const own: SheetAction[] = [
      ...(banner.showing === 'shown'
        ? [
            {
              icon: <EyeSlashIcon size={20} />,
              label: text.stop,
              onSelect: () => onStop(banner),
            },
          ]
        : canShowAgain(banner, today)
          ? [
              {
                icon: <EyeIcon size={20} />,
                label: text.showAgain,
                onSelect: () => onShowAgain(banner),
              },
            ]
          : []),
      {
        danger: true,
        icon: <TrashIcon size={20} />,
        label: text.delete,
        onSelect: () => onDelete(banner),
      },
    ]
    return (
      <ActionMenu
        actions={own}
        id={`banner-${place}-${banner.id}`}
        label={label}
        mobileActions={[
          {
            disabled: !sortable || first + index === 0,
            icon: <ArrowUpIcon size={20} />,
            label: text.order.up,
            onSelect: () => onMove(banner, -1),
          },
          {
            disabled: !sortable || first + index === total - 1,
            icon: <ArrowDownIcon size={20} />,
            label: text.order.down,
            onSelect: () => onMove(banner, 1),
          },
          { ...own[0], separated: true },
          ...own.slice(1),
        ]}
      >
        {(trigger) => (
          <IconButton {...trigger} aria-label={label}>
            <DotsThreeVerticalIcon aria-hidden="true" size={20} />
          </IconButton>
        )}
      </ActionMenu>
    )
  }
  const preview = ({ fields }: Banner) => {
    const image = fields.image ?? fields.mobileImage
    const address = image && imageAddress(image)
    return address ? (
      <Image
        alt=""
        bg="$gray200"
        borderRadius="6px"
        display="block"
        flexShrink={0}
        h="40px"
        objectFit="cover"
        src={address}
        w="104px"
      />
    ) : (
      <Center
        bg="$gray200"
        borderRadius="6px"
        color="$caption"
        flexShrink={0}
        h="40px"
        w="104px"
      >
        <ImageIcon aria-hidden="true" size={16} />
      </Center>
    )
  }
  const period = ({ endsOn, startsOn }: Banner) =>
    `${startsOn} ~ ${endsOn ?? text.period.stays}`
  const state = ({ showing }: Banner) => (
    <Badge tone={SHOWING_TONES[showing]}>{text.showing[showing]}</Badge>
  )
  const nameLink = (banner: Banner) => (
    <Link
      className={css({
        _focusVisible: { boxShadow: '0 0 0 2px $primary', outline: 'none' },
        _hover: { textDecoration: 'underline' },
        borderRadius: '4px',
        color: '$title',
        display: 'block',
        overflow: 'hidden',
        overflowWrap: 'anywhere',
        textDecoration: 'none',
        textOverflow: 'ellipsis',
        typography: 'body600',
        whiteSpace: ['normal', 'nowrap'],
      })}
      href={addressOf(banner)}
      title={banner.name}
    >
      {banner.name}
    </Link>
  )

  return (
    <>
      <Box
        bg="$containerBackground"
        border="solid 1px $borderLight"
        borderRadius="12px"
        display={['none', 'block']}
        overflowX="auto"
        pos="relative"
      >
        <Box
          aria-label={text.title}
          as="table"
          borderCollapse="collapse"
          minW="980px"
          selectors={{ '& tbody tr:last-child > *': { borderBottom: 0 } }}
          tableLayout="fixed"
          w="100%"
        >
          <thead>
            <Box as="tr" bg="$gray100" h="48px">
              <Box {...head} as="th" scope="col" w="110px">
                {text.order.label}
              </Box>
              <Box {...head} as="th" scope="col" w="136px">
                {text.preview}
              </Box>
              <Box {...head} as="th" scope="col">
                {text.banner}
              </Box>
              {translated && (
                <Box {...head} as="th" scope="col" w="130px">
                  {text.languages}
                </Box>
              )}
              <Box {...head} as="th" scope="col" w="240px">
                {text.period.label}
              </Box>
              <Box {...head} as="th" scope="col" w="120px">
                {text.status}
              </Box>
              <Box
                {...head}
                aria-label={text.actions}
                as="th"
                scope="col"
                w="68px"
              />
            </Box>
          </thead>
          <tbody>
            {!rows &&
              LOADING_ROWS.map((row) => (
                <Box key={row} as="tr" h="64px">
                  <Box {...cell} as="td" colSpan={6}>
                    <Skeleton height="12px" width="320px" />
                  </Box>
                </Box>
              ))}
            {rows?.map((banner, index) => (
              <Box key={banner.id} as="tr" h="64px">
                <Box {...cell} as="td">
                  <OrderButtons
                    count={total}
                    index={first + index}
                    locked={!sortable}
                    name={banner.name}
                    onMove={(by) => onMove(banner, by)}
                    text={text.order}
                  />
                </Box>
                <Box {...cell} as="td">
                  {preview(banner)}
                </Box>
                <Box {...cell} as="th" scope="row">
                  <VStack gap="2px">
                    {nameLink(banner)}
                    {banner.fields.link && (
                      <Text {...oneLine} color="$caption" typography="caption">
                        {banner.fields.link}
                      </Text>
                    )}
                  </VStack>
                </Box>
                {translated && (
                  <Box {...cell} as="td">
                    <LanguageMarks languages={banner.languages} text={words} />
                  </Box>
                )}
                <Box
                  {...cell}
                  {...oneLine}
                  as="td"
                  color="$text"
                  typography="body"
                >
                  {period(banner)}
                </Box>
                <Box {...cell} as="td">
                  <Flex>{state(banner)}</Flex>
                </Box>
                <Box {...cell} as="td">
                  {menu(banner, 'row', index)}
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
            <Box key={row} as="li" h="152px">
              <Skeleton height="100%" width="100%" />
            </Box>
          ))}
        {rows?.map((banner, index) => (
          <Flex
            key={banner.id}
            as="li"
            bg="$containerBackground"
            border="solid 1px $borderLight"
            borderRadius="12px"
            gap="12px"
            p="16px"
          >
            <VStack flex="1" gap="6px" minW="0">
              {nameLink(banner)}
              {banner.fields.link && (
                <Text
                  color="$caption"
                  overflowWrap="anywhere"
                  typography="caption"
                >
                  {banner.fields.link}
                </Text>
              )}
              <Text color="$caption" typography="caption">
                {period(banner)}
              </Text>
              <Flex
                alignItems="center"
                columnGap="10px"
                flexWrap="wrap"
                rowGap="6px"
              >
                {preview(banner)}
                {state(banner)}
                {translated && (
                  <LanguageMarks languages={banner.languages} text={words} />
                )}
              </Flex>
            </VStack>
            {menu(banner, 'card', index)}
          </Flex>
        ))}
      </VStack>
    </>
  )
}
