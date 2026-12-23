'use client'

import { Pagination } from '@devup-ui/components'
import { Box, Flex, Text } from '@devup-ui/react'

import { SelectField } from '@/components/common/SelectField'
import { PAGE_SIZES } from '@/lib/list-query'
import { useLocale } from '@/lib/locale'

import { listText } from './list-text'

/** How many rows there are, and the way to the others. */
export function ListPages({
  onChange,
  onPageSize,
  page,
  pageSize,
  total,
}: {
  onChange: (page: number) => void
  onPageSize: (pageSize: number) => void
  page: number
  pageSize: number
  total: number
}) {
  const locale = useLocale()
  const text = listText(locale)
  const pages = Math.ceil(total / pageSize)
  return (
    <Flex
      alignItems="center"
      flexDirection={['column', 'row']}
      gap="16px"
      lang={locale}
    >
      <Text
        color="$caption"
        display={['none', 'block']}
        flex="1"
        typography="body"
      >
        {text.total(total)}
      </Text>
      {pages > 1 && (
        <Pagination
          aria-label={text.pages}
          getPageLabel={text.page}
          onPageChange={onChange}
          page={page}
          totalPages={pages}
        />
      )}
      <Flex flex={['none', '1']} justifyContent="flex-end">
        {/* Stays once there are more rows than the smallest page holds. */}
        {total > PAGE_SIZES[0] && (
          <Box w="120px">
            <SelectField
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
    </Flex>
  )
}
