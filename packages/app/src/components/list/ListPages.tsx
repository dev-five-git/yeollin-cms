'use client'

import { Pagination } from '@devup-ui/components'
import { Box, css, Flex, Grid, Text } from '@devup-ui/react'
import { CaretLeftIcon } from '@phosphor-icons/react/dist/ssr/CaretLeft'
import { CaretRightIcon } from '@phosphor-icons/react/dist/ssr/CaretRight'

import { IconButton } from '@/components/common/IconButton'
import { SelectField } from '@/components/common/SelectField'
import { PAGE_SIZES } from '@/lib/list-query'
import { useLocale } from '@/lib/locale'

import { listText } from './list-text'

/** How many rows there are, and the way to the others. Figma: 127:211968. */
export function ListPages({
  hideTotal = false,
  onChange,
  onPageSize,
  page,
  pageSize,
  total,
  totalText,
}: {
  /** The total is already on the page. */
  hideTotal?: boolean
  onChange: (page: number) => void
  /** Left out where the size is fixed. */
  onPageSize?: (pageSize: number) => void
  page: number
  pageSize: number
  total: number
  /** The total in words, where the usual ones do not fit. */
  totalText?: string
}) {
  const locale = useLocale()
  const text = listText(locale)
  const pages = Math.ceil(total / pageSize)
  return (
    <Grid
      alignItems="center"
      display={[pages > 1 ? 'grid' : 'none', 'grid']}
      gridTemplateColumns={['1fr', '1fr auto 1fr']}
      lang={locale}
      minH="32px"
    >
      <Text color="$caption" display={['none', 'block']} typography="body">
        {!hideTotal && (totalText ?? text.total(total))}
      </Text>
      <Box>
        {pages > 1 && (
          <>
            <Box display={['none', 'block']}>
              <Pagination
                aria-label={text.pages}
                classNames={{
                  button: css({
                    selectors: {
                      // On a darker ground the number would be hard to read.
                      '&[aria-current=page]:hover': { bg: '$primaryBg' },
                    },
                  }),
                  list: css({ gap: '2px' }),
                }}
                colors={{
                  primaryBackground: 'var(--gray100)',
                  primaryText: 'var(--link)',
                  selectedBackground: 'var(--primaryBg)',
                }}
                ends="numbers"
                getPageLabel={text.page}
                labels={{ next: text.next, previous: text.previous }}
                onPageChange={onChange}
                page={page}
                totalPages={pages}
                variant="clear"
              />
            </Box>
            <Flex
              alignItems="center"
              aria-label={text.pages}
              as="nav"
              display={['flex', 'none']}
              gap="16px"
              justifyContent="center"
            >
              <IconButton
                aria-label={text.previous}
                disabled={page <= 1}
                onClick={() => onChange(page - 1)}
                outlined
              >
                <CaretLeftIcon aria-hidden="true" size={20} />
              </IconButton>
              <Text aria-live="polite" color="$title" typography="body600">
                {text.pageOf(page, pages)}
              </Text>
              <IconButton
                aria-label={text.next}
                disabled={page >= pages}
                onClick={() => onChange(page + 1)}
                outlined
              >
                <CaretRightIcon aria-hidden="true" size={20} />
              </IconButton>
            </Flex>
          </>
        )}
      </Box>
      <Flex display={['none', 'flex']} justifyContent="flex-end">
        {/* Stays once there are more rows than the smallest page holds, so
            there is a way back from a page that shows them all. */}
        {onPageSize && total > PAGE_SIZES[0] && (
          <Box w={locale === 'en' ? '124px' : '104px'}>
            <SelectField
              compact
              hideLabel
              id="page-size"
              label={text.perPage}
              onChange={(value) => onPageSize(Number(value))}
              options={PAGE_SIZES.map((size) => ({
                label: text.perPageOption(size),
                value: String(size),
              }))}
              value={String(pageSize)}
            />
          </Box>
        )}
      </Flex>
    </Grid>
  )
}
