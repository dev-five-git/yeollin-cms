'use client'

import { Box, css, Flex, Text, VStack } from '@devup-ui/react'
import { DotsThreeVerticalIcon } from '@phosphor-icons/react/dist/ssr/DotsThreeVertical'
import { EyeIcon } from '@phosphor-icons/react/dist/ssr/Eye'
import { FileTextIcon } from '@phosphor-icons/react/dist/ssr/FileText'
import { PencilSimpleIcon } from '@phosphor-icons/react/dist/ssr/PencilSimple'
import { TrashIcon } from '@phosphor-icons/react/dist/ssr/Trash'
import Link from 'next/link'
import type { ReactNode } from 'react'

import { ActionMenu } from '@/components/common/ActionMenu'
import { Button } from '@/components/common/Button'
import { IconButton } from '@/components/common/IconButton'
import { Skeleton } from '@/components/common/Skeleton'
import { WholeDays } from '@/components/common/WholeDays'
import { contentText } from '@/components/content/list-words'
import { cell, head } from '@/components/list/table'
import { nativeName } from '@/lib/content-edit'
import { useVisit } from '@/lib/leave'
import { useLocale } from '@/lib/locale'
import { nameOf } from '@/lib/names'
import { pressRowLink, wholeCell } from '@/lib/press-row'
import { pressTitle } from '@/lib/press-title'

import {
  addressOf,
  newAddress,
  type PolicyKind,
  versionAddress,
  type VersionSummary,
} from './api'
import { type PoliciesText, VERSION } from './policies-text'
import { StatusBadge } from './StatusBadge'

const LOADING_ROWS = [0, 1]
const ROOMY = { ...cell, py: '10px' } as const

/** A table, or cards on mobile. Figma: 10:36610 and 124:182260. */
export function PolicyRows({
  kinds,
  languages,
  message,
  onDelete,
  onRename,
  text,
}: {
  /** Nothing while they load. */
  kinds?: PolicyKind[]
  /** Of the site, the default one first. */
  languages: string[]
  /** Instead of the rows. */
  message?: ReactNode
  onDelete: (kind: PolicyKind) => void
  onRename: (kind: PolicyKind) => void
  text: PoliciesText
}) {
  const locale = useLocale()
  const visit = useVisit()
  const { states } = contentText(locale, VERSION[locale])

  const link = (kind: PolicyKind) => {
    const name = nameOf(kind.names, locale, languages[0])
    return (
      <Link
        className={css({
          _focusVisible: { boxShadow: '0 0 0 2px $primary', outline: 'none' },
          _hover: { textDecoration: 'underline' },
          borderRadius: '4px',
          color: '$title',
          overflowWrap: 'anywhere',
          textDecoration: 'none',
          typography: 'body600',
          wordBreak: 'keep-all',
        })}
        href={addressOf(kind)}
      >
        {name}
      </Link>
    )
  }
  const since = ({ effectiveOn, number }: VersionSummary) =>
    [`v${number}`, effectiveOn && text.from(effectiveOn)]
      .filter(Boolean)
      .join(' · ')
  /** Languages that visitors do not get. */
  const unfinished = ({ languages: all }: VersionSummary) => {
    const left = all.filter(({ state }) => state !== 'complete')
    return (
      languages.length > 1 &&
      left.length > 0 && (
        <Text color="$caption" typography="caption" wordBreak="keep-all">
          {left
            .map((one) => `${nativeName(one.locale)} ${states[one.state]}`)
            .join(' · ')}
        </Text>
      )
    )
  }
  const next = (version: VersionSummary) => (
    <VStack gap={['6px', '2px']}>
      <Flex alignItems="center" gap="8px">
        <StatusBadge status={version.status} text={text} />
        <Text color="$text" typography="body">
          <WholeDays>{since(version)}</WholeDays>
        </Text>
      </Flex>
      {unfinished(version)}
    </VStack>
  )
  const begin = (kind: PolicyKind) => (
    <Flex>
      <Button
        onClick={() => visit(newAddress(kind.id))}
        size="sm"
        variant="secondary"
      >
        {text.begin}
      </Button>
    </Flex>
  )
  const menu = (kind: PolicyKind, place: 'card' | 'row') => {
    const { id, inForce, next: coming, started } = kind
    const label = text.menuOf(nameOf(kind.names, locale, languages[0]))
    return (
      <ActionMenu
        actions={[
          {
            icon: <FileTextIcon size={20} />,
            label: coming
              ? text.continue(coming.number)
              : inForce
                ? text.writeNew
                : text.begin,
            onSelect: () =>
              visit(
                coming
                  ? versionAddress(coming.id)
                  : newAddress(id, inForce?.id),
              ),
          },
          ...(inForce
            ? [
                {
                  icon: <EyeIcon size={20} />,
                  label: text.seeInForce(inForce.number),
                  onSelect: () => visit(versionAddress(inForce.id)),
                },
              ]
            : []),
          {
            icon: <PencilSimpleIcon size={20} />,
            label: text.kind.edit,
            onSelect: () => onRename(kind),
          },
          {
            danger: true,
            disabled: started > 0,
            icon: <TrashIcon size={20} />,
            label: text.delete,
            note: started > 0 ? text.kind.keep : undefined,
            onSelect: () => onDelete(kind),
            separated: true,
          },
        ]}
        id={`policy-${place}-${id}`}
        label={label}
        width={220}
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
        {!message && (
          <Box
            aria-label={text.title}
            as="table"
            borderCollapse="collapse"
            minW="700px"
            selectors={{ '& tbody tr:last-child > *': { borderBottom: 0 } }}
            tableLayout="fixed"
            w="100%"
          >
            <thead>
              <Box as="tr" bg="$gray100" h="48px">
                <Box {...head} as="th" scope="col">
                  {text.columns.kind}
                </Box>
                <Box
                  {...head}
                  as="th"
                  scope="col"
                  w={['220px', null, null, '260px']}
                >
                  {text.columns.inForce}
                </Box>
                <Box {...head} as="th" scope="col" w="260px">
                  {text.columns.next}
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
              {!kinds &&
                LOADING_ROWS.map((row) => (
                  <Box key={row} as="tr" h="56px">
                    <Box {...cell} as="td" colSpan={4}>
                      <Skeleton height="12px" width="320px" />
                    </Box>
                  </Box>
                ))}
              {kinds?.map((kind) => (
                <Box
                  key={kind.id}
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
                  <Box {...ROOMY} as="th" scope="row">
                    {link(kind)}
                  </Box>
                  <Box {...ROOMY} as="td">
                    {kind.inForce ? (
                      <VStack gap="2px">
                        <Text color="$text" typography="body">
                          <WholeDays>{since(kind.inForce)}</WholeDays>
                        </Text>
                        {unfinished(kind.inForce)}
                      </VStack>
                    ) : (
                      <Text color="$caption" typography="body">
                        {kind.next ? '-' : text.none}
                      </Text>
                    )}
                  </Box>
                  <Box {...ROOMY} as="td">
                    {kind.next ? (
                      next(kind.next)
                    ) : kind.inForce ? (
                      <Text color="$caption" typography="body">
                        -
                      </Text>
                    ) : (
                      begin(kind)
                    )}
                  </Box>
                  <Box {...ROOMY} as="td" className={wholeCell} px="14px">
                    {menu(kind, 'row')}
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
          {!kinds &&
            LOADING_ROWS.map((row) => (
              <Box key={row} as="li" h="111px">
                <Skeleton height="100%" width="100%" />
              </Box>
            ))}
          {kinds?.map((kind) => (
            <Flex
              key={kind.id}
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
                {link(kind)}
                {kind.inForce && (
                  <Text color="$caption" typography="caption">
                    <WholeDays>
                      {`${text.columns.inForce} ${since(kind.inForce)}`}
                    </WholeDays>
                  </Text>
                )}
                {kind.inForce && unfinished(kind.inForce)}
                {kind.next ? next(kind.next) : !kind.inForce && begin(kind)}
              </VStack>
              {menu(kind, 'card')}
            </Flex>
          ))}
        </VStack>
      )}
    </>
  )
}
