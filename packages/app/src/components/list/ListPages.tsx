'use client'

import { Pagination } from '@devup-ui/components'
import { Flex, Text } from '@devup-ui/react'

import { useLocale } from '@/lib/locale'

import { listText } from './list-text'

/** How many rows there are, and the way to the others. */
export function ListPages({
  onChange,
  page,
  pageSize,
  total,
}: {
  onChange: (page: number) => void
  page: number
  pageSize: number
  total: number
}) {
  const text = listText(useLocale())
  const pages = Math.ceil(total / pageSize)
  return (
    <Flex
      alignItems="center"
      flexWrap="wrap"
      gap="16px"
      justifyContent={['center', 'space-between']}
    >
      <Text color="$caption" display={['none', 'block']} typography="body">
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
    </Flex>
  )
}
