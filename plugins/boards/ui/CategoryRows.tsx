'use client'

import { Box, Flex, Text, VStack } from '@devup-ui/react'
import { ArrowDownIcon } from '@phosphor-icons/react/dist/ssr/ArrowDown'
import { ArrowUpIcon } from '@phosphor-icons/react/dist/ssr/ArrowUp'
import { DotsThreeVerticalIcon } from '@phosphor-icons/react/dist/ssr/DotsThreeVertical'
import { PencilSimpleIcon } from '@phosphor-icons/react/dist/ssr/PencilSimple'
import { TrashIcon } from '@phosphor-icons/react/dist/ssr/Trash'

import { ActionMenu } from '@/components/common/ActionMenu'
import { Button } from '@/components/common/Button'
import { IconButton } from '@/components/common/IconButton'
import { OrderButtons } from '@/components/list/OrderButtons'
import { cell, head, oneLine } from '@/components/list/table'

import type { CategoryDraft } from './board-draft'
import type { BoardsText } from './boards-text'

/** What `focusCategory` looks for. */
const ROW = 'data-category'

/** After one was deleted: to the one that took its place, or to `otherwise`. */
export function focusCategory(index: number, otherwise: string) {
  requestAnimationFrame(() => {
    // The dialog gives the focus back once it is closed.
    if (document.querySelector('dialog[open]')) {
      return focusCategory(index, otherwise)
    }
    const rows = [...document.querySelectorAll<HTMLElement>(`[${ROW}]`)].filter(
      (row) => row.offsetParent,
    )
    const next = rows[index]?.querySelector<HTMLElement>(
      'button:not(:disabled)',
    )
    ;(next ?? document.getElementById(otherwise))?.focus()
  })
}

/** Categories in the order in which people choose them. Figma: 260:71368. */
export function CategoryRows({
  categories,
  languages,
  onChange,
  onDelete,
  onMove,
  text,
}: {
  categories: CategoryDraft[]
  /** The default one first. */
  languages: string[]
  onChange: (category: CategoryDraft) => void
  onDelete: (category: CategoryDraft) => void
  onMove: (index: number, by: -1 | 1) => void
  text: BoardsText
}) {
  const words = text.categories
  const [owner, ...others] = languages
  const rows = categories.map((category) => {
    const { names } = category
    const name = names[owner] || (Object.values(names).find(Boolean) ?? '')
    const translations = others.flatMap((code) => names[code] || []).join(' · ')
    return { category, name, translations }
  })

  return (
    <>
      <Box
        bg="$containerBackground"
        border="solid 1px $borderLight"
        borderRadius="12px"
        // The names would have no room next to the other columns.
        display={['none', null, null, 'block']}
        overflow="hidden"
      >
        <Box
          aria-label={words.label}
          as="table"
          borderCollapse="collapse"
          selectors={{ '& tbody tr:last-child > *': { borderBottom: 0 } }}
          tableLayout="fixed"
          w="100%"
        >
          <thead>
            <Box as="tr" bg="$gray100" h="48px">
              <Box {...head} as="th" scope="col" w="110px">
                {words.order}
              </Box>
              <Box {...head} as="th" scope="col">
                {words.title}
              </Box>
              <Box {...head} as="th" scope="col" w="110px">
                {words.posts}
              </Box>
              <Box
                {...head}
                aria-label={text.actions}
                as="th"
                scope="col"
                w="142px"
              />
            </Box>
          </thead>
          <tbody>
            {rows.map(({ category, name, translations }, index) => (
              <Box key={category.key} {...{ [ROW]: '' }} as="tr" h="64px">
                <Box {...cell} as="td">
                  <OrderButtons
                    count={rows.length}
                    index={index}
                    name={name}
                    onMove={(by) => onMove(index, by)}
                    text={words}
                  />
                </Box>
                <Box {...cell} as="th" scope="row">
                  <VStack gap="2px">
                    <Text
                      {...oneLine}
                      color="$title"
                      title={name}
                      typography="body600"
                    >
                      {name}
                    </Text>
                    {translations && (
                      <Text {...oneLine} color="$caption" typography="caption">
                        {translations}
                      </Text>
                    )}
                  </VStack>
                </Box>
                <Box {...cell} as="td" color="$caption" typography="caption">
                  {words.postCount(category.posts)}
                </Box>
                <Box {...cell} as="td">
                  <Flex gap="8px" justifyContent="flex-end">
                    <Button
                      aria-label={`${name}: ${text.change}`}
                      onClick={() => onChange(category)}
                      size="sm"
                      variant="secondary"
                    >
                      {text.change}
                    </Button>
                    <Button
                      aria-label={`${name}: ${text.delete}`}
                      onClick={() => onDelete(category)}
                      size="sm"
                      variant="secondary"
                    >
                      {text.delete}
                    </Button>
                  </Flex>
                </Box>
              </Box>
            ))}
          </tbody>
        </Box>
      </Box>

      <VStack
        as="ul"
        display={['flex', null, null, 'none']}
        gap="8px"
        listStyle="none"
        m="0"
        p="0"
      >
        {rows.map(({ category, name, translations }, index) => (
          <Flex
            key={category.key}
            {...{ [ROW]: '' }}
            as="li"
            border="solid 1px $borderLight"
            borderRadius="12px"
            gap="12px"
            p="16px"
          >
            <VStack flex="1" gap="6px" minW="0">
              <Text color="$title" overflowWrap="anywhere" typography="body600">
                {name}
              </Text>
              <Text
                color="$caption"
                overflowWrap="anywhere"
                typography="caption"
              >
                {[translations, words.postsIn(category.posts)]
                  .filter(Boolean)
                  .join(' · ')}
              </Text>
            </VStack>
            <ActionMenu
              actions={[
                {
                  disabled: index === 0,
                  icon: <ArrowUpIcon size={20} />,
                  label: words.up,
                  onSelect: () => onMove(index, -1),
                },
                {
                  disabled: index === rows.length - 1,
                  icon: <ArrowDownIcon size={20} />,
                  label: words.down,
                  onSelect: () => onMove(index, 1),
                },
                {
                  icon: <PencilSimpleIcon size={20} />,
                  label: text.change,
                  onSelect: () => onChange(category),
                  separated: true,
                },
                {
                  danger: true,
                  icon: <TrashIcon size={20} />,
                  label: text.delete,
                  onSelect: () => onDelete(category),
                },
              ]}
              id={`category-menu-${category.key}`}
              label={text.menuOf(name)}
            >
              {(trigger) => (
                <IconButton {...trigger} aria-label={text.menuOf(name)}>
                  <DotsThreeVerticalIcon aria-hidden="true" size={20} />
                </IconButton>
              )}
            </ActionMenu>
          </Flex>
        ))}
      </VStack>
    </>
  )
}
