import type { Locale } from '@/lib/locale'

const TEXT = {
  en: {
    allLanguages: 'All languages',
    allStatuses: 'All statuses',
    checkWords: 'Check the spacing and the spelling.',
    checkWordsAndFilters: (languages: boolean) =>
      `Check the spacing and the spelling, or set the ${languages ? 'status and language filters' : 'status filter'} to all.`,
    found: (q: string, count: number) =>
      `${count.toLocaleString()} ${count === 1 ? 'result' : 'results'} for ‘${q}’`,
    language: 'Language',
    moreLetters: 'Enter at least two letters',
    noContent: 'There is no content to search',
    none: (q: string) => `Nothing matches ‘${q}’`,
    scope: (names: string[]) =>
      `Looks in the titles and the text of ${new Intl.ListFormat('en').format(names)}.`,
    search: 'Search titles and text',
    start: 'Enter what you are looking for',
    status: 'Status',
    title: 'Content search',
  },
  ko: {
    allLanguages: '언어 전체',
    allStatuses: '상태 전체',
    checkWords: '띄어쓰기와 철자를 확인해 보세요.',
    checkWordsAndFilters: (languages: boolean) =>
      `띄어쓰기와 철자를 확인하거나, ${languages ? '상태·언어' : '상태'} 필터를 '전체'로 바꿔 보세요.`,
    found: (q: string, count: number) =>
      `‘${q}’ 검색 결과 ${count.toLocaleString()}건`,
    language: '언어',
    moreLetters: '두 글자 이상 입력하세요',
    noContent: '찾을 콘텐츠가 없습니다',
    none: (q: string) => `‘${q}’에 맞는 콘텐츠가 없습니다`,
    scope: (names: string[]) =>
      `${names.join('·')}의 제목과 내용에서 ${names.length > 1 ? '한 번에 ' : ''}찾습니다.`,
    search: '제목이나 내용으로 검색',
    start: '찾을 말을 입력하세요',
    status: '상태',
    title: '콘텐츠 검색',
  },
}

export const searchText = (locale: Locale) => TEXT[locale]
