'use client'

import { Box, css, Flex, Text, VStack } from '@devup-ui/react'
import { ArrowDownIcon } from '@phosphor-icons/react/dist/ssr/ArrowDown'
import { ArrowUpIcon } from '@phosphor-icons/react/dist/ssr/ArrowUp'
import { DotsThreeVerticalIcon } from '@phosphor-icons/react/dist/ssr/DotsThreeVertical'
import { TrashIcon } from '@phosphor-icons/react/dist/ssr/Trash'
import Link from 'next/link'
import type { ReactNode } from 'react'

import { ActionMenu } from '@/components/common/ActionMenu'
import { IconButton } from '@/components/common/IconButton'
import { Skeleton } from '@/components/common/Skeleton'
import { Switch } from '@/components/common/Switch'
import { LanguageMarks } from '@/components/content/LanguageMarks'
import { contentText } from '@/components/content/list-words'
import { OrderButtons } from '@/components/list/OrderButtons'
import { cell, head, oneLine } from '@/components/list/table'
import { marksWidth } from '@/lib/column-width'
import { useLocale } from '@/lib/locale'
import { nameOf } from '@/lib/names'
import { pressRowLink, wholeCell } from '@/lib/press-row'
import { pressTitle } from '@/lib/press-title'

import type { Category, Question } from './api'
import { type FaqText, QUESTION } from './faq-text'

const LOADING_ROWS = [0, 1, 2]

/** A table, or cards on mobile. Figma: 10:30281 and 124:177634. */
export function QuestionRows({
  addressOf,
  categories,
  countOf,
  failed,
  languages,
  message,
  onDelete,
  onMove,
  onPublic,
  questions,
  sortable,
  text,
}: {
  addressOf: (question: Question) => string
  categories: Category[]
  /** How many questions its category has. */
  countOf: (question: Question) => number
  failed: boolean
  /** Of the site, the default one first. */
  languages: string[]
  /** Instead of the rows. */
  message?: ReactNode
  onDelete: (question: Question) => void
  onMove: (question: Question, by: -1 | 1) => void
  onPublic: (question: Question, shown: boolean) => void
  /** Nothing while they load. */
  questions?: Question[]
  /** Nobody can tell where something goes while others are hidden. */
  sortable: boolean
  text: FaqText
}) {
  const locale = useLocale()
  const words = contentText(locale, QUESTION[locale])
  const sorted = categories.length > 0
  // With one language there is nothing to tell apart.
  const translated = languages.length > 1

  const categoryOf = ({ categoryId }: Question) => {
    const found = categories.find(({ id }) => id === categoryId)
    return found && nameOf(found.names, locale, languages[0])
  }
  const link = (question: Question) => (
    <Link
      className={css({
        WebkitBoxOrient: 'vertical',
        // Next to the menu one line would only have room for a few words.
        WebkitLineClamp: ['none', '2'],
        _focusVisible: { boxShadow: '0 0 0 2px $primary', outline: 'none' },
        _hover: { textDecoration: 'underline' },
        borderRadius: '4px',
        color: '$title',
        display: ['block', '-webkit-box', null, 'block'],
        overflow: 'hidden',
        overflowWrap: 'anywhere',
        textDecoration: 'none',
        textOverflow: 'ellipsis',
        typography: 'body600',
        whiteSpace: ['normal', null, null, 'nowrap'],
        wordBreak: 'keep-all',
      })}
      href={addressOf(question)}
      title={question.title}
    >
      {question.title}
    </Link>
  )
  const toggle = (question: Question, states?: { off: string; on: string }) => (
    <Switch
      checked={question.public}
      label={text.public.of(question.title)}
      onChange={(shown) => onPublic(question, shown)}
      words={states}
    />
  )
  const menu = (question: Question, place: 'card' | 'row') => {
    const label = text.menuOf(question.title)
    const remove = {
      danger: true,
      icon: <TrashIcon size={20} />,
      label: text.delete,
      onSelect: () => onDelete(question),
    }
    return (
      <ActionMenu
        actions={[remove]}
        id={`question-${place}-${question.id}`}
        label={label}
        mobileActions={[
          {
            disabled: !sortable || question.place === 1,
            icon: <ArrowUpIcon size={20} />,
            label: text.order.up,
            onSelect: () => onMove(question, -1),
          },
          {
            disabled: !sortable || question.place === countOf(question),
            icon: <ArrowDownIcon size={20} />,
            label: text.order.down,
            onSelect: () => onMove(question, 1),
          },
          { ...remove, separated: true },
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

  return (
    <>
      <Box
        bg="$containerBackground"
        border="solid 1px $borderLight"
        borderRadius="12px"
        display={[message ? 'block' : 'none', 'block']}
        overflowX="auto"
        pos="relative"
      >
        {!failed && (
          <Box
            aria-label={text.title}
            as="table"
            borderCollapse="collapse"
            display={['none', 'table']}
            // Next to the menu there is just enough room for the switches.
            minW={['700px', null, null, '860px']}
            selectors={{ '& tbody tr:last-child > *': { borderBottom: 0 } }}
            tableLayout="fixed"
            w="100%"
          >
            <thead>
              <Box as="tr" bg="$gray100" h="48px">
                <Box {...head} as="th" scope="col" w="110px">
                  {text.order.label}
                </Box>
                <Box {...head} as="th" scope="col">
                  {text.noun}
                </Box>
                {sorted && (
                  <Box
                    {...head}
                    as="th"
                    scope="col"
                    w={['108px', null, null, '140px']}
                  >
                    {text.category.label}
                  </Box>
                )}
                {translated && (
                  <Box
                    {...head}
                    as="th"
                    scope="col"
                    styleVars={{ width: marksWidth(languages.length) }}
                    w="var(--width)"
                  >
                    {text.languages}
                  </Box>
                )}
                <Box
                  {...head}
                  as="th"
                  scope="col"
                  w={['84px', null, null, '120px']}
                >
                  {text.public.label}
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
              {!questions &&
                LOADING_ROWS.map((row) => (
                  <Box key={row} as="tr" h="56px">
                    <Box {...cell} as="td" colSpan={6}>
                      <Skeleton height="12px" width="320px" />
                    </Box>
                  </Box>
                ))}
              {questions?.map((question) => (
                <Box
                  key={question.id}
                  _hover={{ bg: '$rowHover' }}
                  as="tr"
                  cursor="pointer"
                  h="56px"
                  onClick={pressRowLink}
                  styleVars={{
                    iconHover: 'light-dark(var(--gray200), var(--gray300))',
                  }}
                  transition="background-color 160ms"
                >
                  <Box {...cell} as="td" data-own>
                    <OrderButtons
                      count={countOf(question)}
                      index={question.place - 1}
                      locked={!sortable}
                      name={question.title}
                      onMove={(by) => onMove(question, by)}
                      text={text.order}
                    />
                  </Box>
                  <Box {...cell} as="th" scope="row">
                    {link(question)}
                  </Box>
                  {sorted && (
                    <Box {...cell} as="td">
                      <Text
                        {...oneLine}
                        color="$text"
                        display="block"
                        title={categoryOf(question)}
                        typography="body"
                      >
                        {categoryOf(question) ?? '-'}
                      </Text>
                    </Box>
                  )}
                  {translated && (
                    <Box {...cell} as="td">
                      <LanguageMarks
                        languages={question.languages}
                        text={words}
                      />
                    </Box>
                  )}
                  <Box {...cell} as="td" className={wholeCell}>
                    {toggle(question)}
                  </Box>
                  <Box {...cell} as="td" className={wholeCell}>
                    {menu(question, 'row')}
                  </Box>
                </Box>
              ))}
            </tbody>
          </Box>
        )}
        {message}
      </Box>
      {!message && (
        <VStack
          as="ul"
          display={['flex', 'none']}
          gap="8px"
          listStyle="none"
          m="0"
          p="0"
        >
          {!questions &&
            LOADING_ROWS.map((row) => (
              <Box key={row} as="li" h="111px">
                <Skeleton height="100%" width="100%" />
              </Box>
            ))}
          {questions?.map((question) => (
            <Flex
              key={question.id}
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
                {link(question)}
                {sorted && (
                  <Text color="$caption" typography="caption">
                    {question.categoryId
                      ? text.category.of(categoryOf(question) ?? '-')
                      : text.category.none}
                  </Text>
                )}
                <Flex
                  alignItems="center"
                  columnGap="10px"
                  flexWrap="wrap"
                  rowGap="6px"
                >
                  {translated && (
                    <LanguageMarks
                      languages={question.languages}
                      text={words}
                    />
                  )}
                  {toggle(question, {
                    off: text.public.private,
                    on: text.public.label,
                  })}
                </Flex>
              </VStack>
              {menu(question, 'card')}
            </Flex>
          ))}
        </VStack>
      )}
    </>
  )
}
