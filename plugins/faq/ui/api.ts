import { keepPreviousData, queryOptions } from '@tanstack/react-query'

import type { EntryItem } from '@/components/entry/EntryEditor'
import { requestTo } from '@/components/entry/request'
import { contentKey, ContentRequestError } from '@/lib/content'
import type { Names } from '@/lib/names'
import type { RichText } from '@/lib/rich-text'

export const FAQ_PATH = '/faq'
export const SETTINGS_PATH = '/faq/settings'
/** What the list calls questions without a category. */
export const NO_CATEGORY = 'none'

export interface Category {
  id: string
  names: Names
  /** How many questions it has, public or not. */
  questions: number
}

export interface QuestionFields {
  answer: RichText
}

export interface Question extends EntryItem {
  /** Nothing without a category. */
  categoryId: string | null
  fields: QuestionFields
  /** Counted from 1 in its category. */
  place: number
  /** Whether it is on the site. */
  public: boolean
  title: string
}

/** In the order in which visitors see them. */
export interface Categories {
  categories: Category[]
  /** How many questions have no category. */
  uncategorized: number
}

export interface QuestionPage extends Categories {
  page: number
  pageSize: number
  questions: Question[]
  total: number
}

export const request = requestTo('/api/faq')

/** Lists of questions and of categories, which count them. */
export const faqKey = [...contentKey, 'faq']

export const categoriesQuery = queryOptions({
  queryFn: () => request<Categories>('/categories'),
  queryKey: [...faqKey, 'categories'],
  staleTime: 0,
})

/** What the list is narrowed down by. Empty for everything. */
export interface QuestionConditions {
  category: string
  incomplete: string
  page: number
  pageSize: number
  search: string
}

/** A page of the list. The last one stays on screen until the next arrives. */
export const questionsQuery = ({
  category,
  incomplete,
  page,
  pageSize,
  search,
}: QuestionConditions) =>
  queryOptions({
    placeholderData: keepPreviousData,
    queryFn: () =>
      request<QuestionPage>(
        `?${new URLSearchParams({
          page: String(page),
          pageSize: String(pageSize),
          ...(category && { category }),
          ...(incomplete && { incomplete }),
          ...(search && { search }),
        })}`,
      ),
    queryKey: [...faqKey, 'list', category, incomplete, search, page, pageSize],
    // Someone has deleted the category. Asking again would not bring it back.
    retry: (count, cause) =>
      !(cause instanceof ContentRequestError && cause.status === 404) &&
      count < 3,
  })
