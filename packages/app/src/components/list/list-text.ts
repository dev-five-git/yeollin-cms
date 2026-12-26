import type { Locale } from '@/lib/locale'

/** Words that every list uses. */
const TEXT = {
  en: {
    apply: 'Apply',
    clear: 'Clear filters',
    clearSelection: 'Clear selection',
    failed: 'Could not load the list',
    filter: 'Filter',
    loading: 'Loading',
    next: 'Next page',
    none: 'Nothing matches the filters',
    page: (page: number) => `Page ${page}`,
    pageOf: (page: number, pages: number) => `${page} / ${pages}`,
    pages: 'Pages',
    perPage: 'Rows on a page',
    perPageOption: (count: number) => `${count} per page`,
    previous: 'Previous page',
    retry: 'Try again',
    select: (title: string) => `Select ${title}`,
    selectAll: 'Select all',
    selected: (count: number) => `${count} selected`,
    total: (count: number) => `${count.toLocaleString()} total`,
  },
  ko: {
    apply: '적용',
    clear: '조건 지우기',
    clearSelection: '선택 해제',
    failed: '목록을 불러오지 못했습니다',
    filter: '필터',
    loading: '불러오는 중',
    next: '다음 쪽',
    none: '조건에 맞는 항목이 없습니다',
    page: (page: number) => `${page}쪽`,
    pageOf: (page: number, pages: number) => `${page} / ${pages}쪽`,
    pages: '쪽 번호',
    perPage: '한 쪽 개수',
    perPageOption: (count: number) => `${count}개씩`,
    previous: '이전 쪽',
    retry: '다시 시도',
    select: (title: string) => `${title} 선택`,
    selectAll: '전체 선택',
    selected: (count: number) => `${count}건 선택`,
    total: (count: number) => `총 ${count.toLocaleString()}건`,
  },
}

export const listText = (locale: Locale) => TEXT[locale]
