'use client'

import { Box, Flex, Text, VStack } from '@devup-ui/react'
import { useQuery, useQueryClient } from '@tanstack/react-query'

import { Alert } from '@/components/common/Alert'
import { Badge } from '@/components/common/Badge'
import { FieldError } from '@/components/common/Field'
import { SelectField } from '@/components/common/SelectField'
import { Switch } from '@/components/common/Switch'
import { TextField } from '@/components/common/TextField'
import { SideCard } from '@/components/content/SideCard'
import { RichTextEditor } from '@/components/editor/RichTextEditor'
import {
  EntryEditor,
  type EntryKind,
  type Errors,
  type FieldsProps,
  type SharedProps,
} from '@/components/entry/EntryEditor'
import { isEmpty } from '@/lib/content-draft'
import { type Locale, useLocale } from '@/lib/locale'
import { nameOf } from '@/lib/names'
import { plainText, type RichText } from '@/lib/rich-text'
import { siteLanguagesQuery } from '@/lib/site'
import { showToast } from '@/lib/toast'

import {
  categoriesQuery,
  type Category,
  type Question,
  type QuestionFields,
  request,
} from './api'
import { type FaqText, faqText, QUESTION } from './faq-text'

/** What people write in one language. */
interface Written {
  answer: RichText
  /** The question. */
  title: string
}

interface Shared {
  /** Empty for none. */
  categoryId: string
  public: boolean
}

const BLANK: Written = { answer: { html: '' }, title: '' }

const questionKind = (
  text: FaqText,
  begin: Shared,
  categoryName: (id: string) => string,
  reload: () => Promise<Category[]>,
): EntryKind<Question, Written, Shared> => ({
  begin,
  blank: BLANK,
  bodyOf: ({ answer, title }) => ({ fields: { answer }, title }),
  differences: (mine, latest) => [
    {
      label: text.heading.label,
      latest: latest.written.title,
      mine: mine.written.title,
      part: 'content',
    },
    {
      label: text.answer.label,
      latest: plainText(latest.written.answer),
      mine: plainText(mine.written.answer),
      part: 'content',
    },
    {
      label: text.category.label,
      latest: categoryName(latest.shared.categoryId),
      mine: categoryName(mine.shared.categoryId),
      part: 'options',
    },
  ],
  failure: async (code) => {
    if (code !== 'UNKNOWN_CATEGORY') return
    // Someone has deleted it. Without any other, there is no field to say so.
    const left = await reload()
    const errors: Errors = {}
    if (left.length > 0) errors.categoryId = text.category.gone
    else showToast(text.category.gone, 'error')
    return { errors, shared: { categoryId: '' } }
  },
  id: 'question',
  isShown: (question) => question.public,
  locked: ({ answer, title }) =>
    title.trim() && !isEmpty(answer) ? undefined : text.locked,
  nameOf: ({ title }) => title,
  noun: QUESTION,
  order: ['title', 'answer', 'categoryId'],
  reasons: {
    answer: ['answer', text.answer.needed],
    title: ['title', text.heading.error],
  },
  request,
  // A private question can do without an answer.
  settles: (next) => ('public' in next ? ['answer'] : []),
  sharedOf: ({ categoryId, public: shown }) => ({
    categoryId: categoryId ?? '',
    public: shown,
  }),
  sourceTitle: text.source,
  text,
  writtenOf: ({ fields, title }) => ({
    answer: (fields as Partial<QuestionFields>).answer ?? BLANK.answer,
    title,
  }),
  wrong: ({ answer, title }, { public: shown }) => ({
    ...(!title.trim() && { title: text.heading.error }),
    ...(shown && isEmpty(answer) && { answer: text.answer.needed }),
  }),
  wrongIn: ({ answer, title }, complete) => ({
    ...(complete && !title.trim() && { title: text.heading.error }),
    ...(complete && isEmpty(answer) && { answer: text.answer.error }),
  }),
})

/** Writes one question in every language. Figma: CT-08 (10:30650). */
export function QuestionEditor({
  category,
  ...props
}: {
  /** What the list shows, for a new question to begin with. */
  category: string | null
  /** Null for a new question. */
  id: string | null
  /** To begin with, if it is one of the others. */
  language: string | null
  listAddress: string
  onClose: () => void
}) {
  const locale = useLocale()
  const text = faqText(locale)
  const client = useQueryClient()
  const categories = useQuery(categoriesQuery).data?.categories ?? []
  const owner = useQuery(siteLanguagesQuery).data?.[0] ?? 'ko'
  const called = ({ names }: Category) => nameOf(names, locale, owner)
  const known = categories.some(({ id }) => id === category)

  return (
    <EntryEditor
      {...props}
      badge={(question) => (
        <Badge tone={question.public ? 'success' : 'neutral'}>
          {question.public ? text.public.label : text.public.private}
        </Badge>
      )}
      fields={(fields) => <Fields {...fields} text={text} />}
      kind={questionKind(
        text,
        { categoryId: (known && category) || '', public: true },
        (id) => {
          const found = categories.find((one) => one.id === id)
          return found ? called(found) : text.category.none
        },
        async () => (await client.fetchQuery(categoriesQuery)).categories,
      )}
      shared={(shared, question) => (
        <PublicCard
          {...shared}
          categories={categories.map((one) => ({
            label: called(one),
            value: one.id,
          }))}
          locale={locale}
          saved={question?.public ?? false}
        />
      )}
      translate={() => BLANK}
    />
  )
}

function Fields({
  errors,
  language,
  text,
  version,
  write,
  written,
}: FieldsProps<Written> & { text: FaqText }) {
  return (
    <VStack
      as="section"
      bg="$containerBackground"
      border="solid 1px $borderLight"
      borderRadius="12px"
      gap="20px"
      p={['16px', '24px']}
    >
      <TextField
        error={errors.title}
        id="question-title"
        label={text.heading.label}
        maxLength={200}
        onChange={(event) => write({ title: event.target.value })}
        placeholder={text.heading.placeholder}
        value={written.title}
      />
      <VStack gap="8px" id="question-answer">
        <Text color="$title" id="question-answer-label" typography="body600">
          {text.answer.label}
        </Text>
        <RichTextEditor
          key={version}
          describedBy="question-answer-error"
          invalid={Boolean(errors.answer)}
          labelledBy="question-answer-label"
          onChange={(answer) => write({ answer })}
          placeholder={text.answer.placeholder}
          suggestAlt={!language}
          value={written.answer}
        />
        {errors.answer && (
          <FieldError id="question-answer">{errors.answer}</FieldError>
        )}
      </VStack>
    </VStack>
  )
}

/** Whether it is on the site, and where. Every language shares this. */
function PublicCard({
  categories,
  errors,
  locale,
  onChange,
  owner,
  saved,
  values,
}: SharedProps<Shared> & {
  categories: { label: string; value: string }[]
  locale: Locale
  /** Whether the site has it now. */
  saved: boolean
}) {
  const text = faqText(locale)
  const changes = Boolean(onChange) && values.public !== saved
  return (
    <SideCard
      help={onChange ? undefined : text.public.help(owner)}
      title={text.public.title}
    >
      <VStack gap="20px">
        <VStack gap="8px">
          <Text color="$title" typography="body600">
            {text.public.label}
          </Text>
          <Flex alignItems="center" h="40px">
            <Switch
              checked={values.public}
              disabled={!onChange}
              label={text.public.label}
              onChange={(shown) => onChange?.({ public: shown })}
              words={{ off: text.public.private, on: text.public.label }}
            />
          </Flex>
        </VStack>
        {/* Always there, so that screen readers tell what comes into it. */}
        <Box aria-live="polite" selectors={{ '&:empty': { mb: '-20px' } }}>
          {changes && (
            <Alert
              title={
                values.public ? text.public.appears : text.public.disappears
              }
              tone="info"
            />
          )}
        </Box>
        {categories.length > 0 && (
          <SelectField
            disabled={!onChange}
            error={errors.categoryId}
            id="question-categoryId"
            label={text.category.label}
            onChange={(categoryId) => onChange?.({ categoryId })}
            options={[{ label: text.category.none, value: '' }, ...categories]}
            value={values.categoryId}
          />
        )}
      </VStack>
    </SideCard>
  )
}
