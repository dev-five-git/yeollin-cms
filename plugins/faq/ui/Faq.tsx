'use client'

import { Box, Flex, Text } from '@devup-ui/react'
import { ArrowCounterClockwiseIcon } from '@phosphor-icons/react/dist/ssr/ArrowCounterClockwise'
import { DotsThreeVerticalIcon } from '@phosphor-icons/react/dist/ssr/DotsThreeVertical'
import { FolderIcon } from '@phosphor-icons/react/dist/ssr/Folder'
import { GearSixIcon } from '@phosphor-icons/react/dist/ssr/GearSix'
import { MagnifyingGlassIcon } from '@phosphor-icons/react/dist/ssr/MagnifyingGlass'
import { PlusIcon } from '@phosphor-icons/react/dist/ssr/Plus'
import { WifiSlashIcon } from '@phosphor-icons/react/dist/ssr/WifiSlash'
import { useQuery, useQueryClient } from '@tanstack/react-query'
import { useRouter, useSearchParams } from 'next/navigation'
import { Suspense, useCallback, useEffect, useState } from 'react'

import { ActionSheet } from '@/components/common/ActionSheet'
import { Button } from '@/components/common/Button'
import { SegmentedControl } from '@/components/common/SegmentedControl'
import { SideScroll } from '@/components/common/SideScroll'
import { contentText } from '@/components/content/list-words'
import { DeleteEntry } from '@/components/entry/DeleteEntry'
import { PageBody } from '@/components/layout/PageBody'
import { ListMessage } from '@/components/list/ListMessage'
import { ListPages } from '@/components/list/ListPages'
import { ListTools } from '@/components/list/ListTools'
import { ContentRequestError } from '@/lib/content'
import { nativeName } from '@/lib/content-edit'
import { beside, focusFirst } from '@/lib/focus'
import { useMoveOn, useVisit } from '@/lib/leave'
import { useListQuery } from '@/lib/list-query'
import { useLocale } from '@/lib/locale'
import { nameOf } from '@/lib/names'
import { useCurrentUser } from '@/lib/session'
import { siteLanguagesQuery } from '@/lib/site'
import { dismissError, showToast } from '@/lib/toast'

import {
  FAQ_PATH,
  faqKey,
  NO_CATEGORY,
  type Question,
  questionsQuery,
  request,
  SETTINGS_PATH,
} from './api'
import { faqText, QUESTION } from './faq-text'
import { QuestionEditor } from './QuestionEditor'
import { QuestionRows } from './QuestionRows'

/** The questions of the site, or the one that `edit` names. */
export function Faq() {
  return (
    // The address is only known in the browser.
    <Suspense>
      <Screen />
    </Suspense>
  )
}

function Screen() {
  const moveOn = useMoveOn()
  const params = useSearchParams()
  const edit = params.get('edit')
  const editing = edit !== null
  // The list and the editor are two screens at one path.
  useEffect(() => dismissError, [editing])

  const addressOf = (id: string | null) => {
    const next = new URLSearchParams(params)
    next.delete('lang')
    if (id === null) next.delete('edit')
    else next.set('edit', id)
    return next.size > 0 ? `${FAQ_PATH}?${next}` : FAQ_PATH
  }
  if (edit === null) return <QuestionList addressOf={addressOf} />
  const list = addressOf(null)
  return (
    <QuestionEditor
      key={edit}
      category={params.get('category')}
      id={edit === 'new' ? null : edit}
      language={params.get('lang')}
      listAddress={list}
      onClose={() => moveOn(list)}
    />
  )
}

/** Figma: CT-07 (10:30281). */
function QuestionList({
  addressOf,
}: {
  /** Of the editor, for `new` as well. It leads back to this list. */
  addressOf: (id: string) => string
}) {
  const locale = useLocale()
  const text = faqText(locale)
  const words = contentText(locale, QUESTION[locale])
  const router = useRouter()
  const visit = useVisit()
  const client = useQueryClient()
  const isAdmin = useCurrentUser()?.role !== 'user'
  const { change, query } = useListQuery<'category'>({ filters: ['category'] })
  const { data, error, isPlaceholderData, refetch } = useQuery(
    questionsQuery(query),
  )
  const languages = useQuery(siteLanguagesQuery).data ?? []
  const [deleting, setDeleting] = useState<Question | null>(null)
  const [menuOpen, setMenuOpen] = useState(false)
  const [busy, setBusy] = useState(false)

  const {
    categories = [],
    questions,
    total = 0,
    uncategorized = 0,
  } = data ?? {}
  const searching = Boolean(query.search || query.incomplete)

  // Someone deleted the category, or the last question of the last page.
  const gone = error instanceof ContentRequestError && error.status === 404
  const past = !isPlaceholderData && questions?.length === 0 && query.page > 1
  useEffect(() => {
    if (gone && query.category) change({ category: '' })
    else if (past) change({ page: query.page - 1 })
  })

  const search = useCallback(
    (value: string) => change({ search: value }),
    [change],
  )

  /** Sends something about one, and shows the list as the server has it then. */
  const send = async (
    { id }: Question,
    [path, method]: [path: string, method: string],
    failure: string,
    body?: object,
    done?: string,
  ) => {
    if (busy) return
    setBusy(true)
    try {
      await request(`/${id}${path}`, method, body)
      if (done) showToast(done)
    } catch (cause) {
      const status = cause instanceof ContentRequestError ? cause.status : 0
      if (
        cause instanceof ContentRequestError &&
        cause.body.code === 'INCOMPLETE'
      ) {
        showToast(text.public.refused, 'error')
        // Otherwise someone else was faster. The list tells what is left to do.
      } else if (status !== 404 && status !== 410) showToast(failure, 'error')
    }
    const after = beside(questions?.map((one) => one.id) ?? [], id)
    await client.invalidateQueries({ queryKey: faqKey })
    setBusy(false)
    setDeleting(null)
    if (method !== 'DELETE') return
    focusFirst([
      ...[id, after].flatMap((one) => [
        `#question-row-${one}`,
        `#question-card-${one}`,
      ]),
      '[data-add="question"]',
    ])
  }

  const settings = () => router.push(SETTINGS_PATH)
  const addButton = (
    <Button
      data-add="question"
      icon={<PlusIcon aria-hidden="true" size={20} />}
      onClick={() => visit(addressOf('new'))}
    >
      {text.add}
    </Button>
  )
  const message =
    error && !data && !gone ? (
      <ListMessage
        failed
        icon={<WifiSlashIcon size={24} />}
        title={text.failed}
      >
        <Button
          icon={<ArrowCounterClockwiseIcon aria-hidden="true" size={20} />}
          onClick={() => void refetch()}
          variant="secondary"
        >
          {text.retry}
        </Button>
      </ListMessage>
    ) : questions?.length === 0 && !past ? (
      searching ? (
        <ListMessage icon={<MagnifyingGlassIcon size={24} />} title={text.none}>
          <Button
            onClick={() => change({ category: '', incomplete: '', search: '' })}
            variant="secondary"
          >
            {text.clear}
          </Button>
        </ListMessage>
      ) : (
        <ListMessage
          icon={<FolderIcon size={24} />}
          title={query.category ? text.emptyCategory : text.empty}
        >
          {addButton}
        </ListMessage>
      )
    ) : undefined

  const chosen =
    query.category === NO_CATEGORY || categories.some(isChosen)
      ? query.category
      : ''
  function isChosen({ id }: { id: string }) {
    return id === query.category
  }

  return (
    <PageBody
      action={
        <>
          {isAdmin && (
            <>
              <Box display={['none', 'block']}>
                <Button
                  icon={
                    <Flex color="$caption">
                      <GearSixIcon aria-hidden="true" size={20} />
                    </Flex>
                  }
                  onClick={settings}
                  variant="secondary"
                >
                  {text.settings}
                </Button>
              </Box>
              <Box
                display={['block', 'none']}
                selectors={{ '& > button': { px: '13px' } }}
              >
                <Button
                  aria-haspopup="dialog"
                  aria-label={text.more}
                  onClick={() => setMenuOpen(true)}
                  variant="secondary"
                >
                  <DotsThreeVerticalIcon aria-hidden="true" size={20} />
                </Button>
              </Box>
              <ActionSheet
                actions={[
                  {
                    icon: <GearSixIcon size={20} />,
                    label: text.settings,
                    onSelect: settings,
                  },
                ]}
                label={text.more}
                large
                onClose={() => setMenuOpen(false)}
                open={menuOpen}
              />
            </>
          )}
          {addButton}
        </>
      }
      title={text.title}
    >
      <ListTools
        before={
          categories.length > 0 && (
            <SideScroll count={categories.length} value={chosen}>
              <SegmentedControl
                fit
                label={text.category.label}
                onChange={(category) => change({ category })}
                options={[
                  { label: text.category.all, value: '' },
                  ...categories.map(({ id, names }) => ({
                    label: nameOf(names, locale, languages[0]),
                    value: id,
                  })),
                  ...(uncategorized > 0 || query.category === NO_CATEGORY
                    ? [{ label: text.category.none, value: NO_CATEGORY }]
                    : []),
                ]}
                outlined
                value={chosen}
              />
            </SideScroll>
          )
        }
        filters={
          languages.length > 1
            ? [
                {
                  id: 'incomplete',
                  label: words.language,
                  options: [
                    { label: words.allLanguages, value: '' },
                    ...languages.map((code) => ({
                      label: words.incomplete(nativeName(code)),
                      value: code,
                    })),
                  ],
                  value: query.incomplete,
                },
              ]
            : []
        }
        // On mobile, clearing the conditions also goes back to all categories.
        onChange={(values) =>
          change('search' in values ? { ...values, category: '' } : values)
        }
        onSearch={search}
        placeholder={text.search}
        search={query.search}
      />
      {total > 0 && (
        <Flex display={['flex', 'none']} justifyContent="flex-end">
          <Text color="$caption" typography="caption">
            {text.total(total)}
          </Text>
        </Flex>
      )}
      <Box aria-busy={!data}>
        <QuestionRows
          addressOf={({ id }) => addressOf(id)}
          categories={categories}
          countOf={({ categoryId }) =>
            categories.find(({ id }) => id === categoryId)?.questions ??
            uncategorized
          }
          failed={Boolean(error && !data)}
          languages={languages}
          message={message}
          onDelete={setDeleting}
          onMove={(question, by) =>
            void send(question, ['/move', 'POST'], text.saveFailed, {
              up: by < 0,
            })
          }
          onPublic={(question, shown) =>
            void send(
              question,
              ['', 'PUT'],
              text.saveFailed,
              { public: shown },
              shown ? text.public.shown : text.public.hidden,
            )
          }
          questions={questions}
          sortable={!searching}
          text={text}
        />
      </Box>
      {total > 0 && (
        <ListPages
          onChange={(page) => change({ page })}
          onPageSize={(pageSize) => change({ pageSize })}
          page={query.page}
          pageSize={query.pageSize}
          total={total}
          totalText={text.total(total)}
        />
      )}
      {deleting && (
        <DeleteEntry
          busy={busy}
          name={deleting.title}
          onClose={() => setDeleting(null)}
          onConfirm={() =>
            void send(
              deleting,
              ['', 'DELETE'],
              text.deleteFailed,
              undefined,
              text.deleted,
            )
          }
          shown={deleting.public}
          text={text}
        />
      )}
    </PageBody>
  )
}
