'use client'

import { Text } from '@devup-ui/react'
import { FolderIcon } from '@phosphor-icons/react/dist/ssr/Folder'
import { PencilSimpleIcon } from '@phosphor-icons/react/dist/ssr/PencilSimple'
import { PlusIcon } from '@phosphor-icons/react/dist/ssr/Plus'
import { TrashIcon } from '@phosphor-icons/react/dist/ssr/Trash'
import { useQuery, useQueryClient } from '@tanstack/react-query'
import { useState } from 'react'

import { Button } from '@/components/common/Button'
import { NameList } from '@/components/common/NameList'
import { Question } from '@/components/common/Question'
import { NamesDialog } from '@/components/content/NamesDialog'
import { PageBody } from '@/components/layout/PageBody'
import { ListMessage } from '@/components/list/ListMessage'
import {
  ArrangedList,
  type ArrangedRow,
} from '@/components/settings/ArrangedList'
import { MenuCard } from '@/components/settings/MenuCard'
import { useMenuSwitch } from '@/components/settings/use-menu-switch'
import { ContentRequestError } from '@/lib/content'
import { beside, focusFirst } from '@/lib/focus'
import { useLocale } from '@/lib/locale'
import { changedFields, useMakeOnce } from '@/lib/make-once'
import { changedNames, nameOf, type Names, otherNames } from '@/lib/names'
import { siteLanguagesQuery } from '@/lib/site'
import { showToast } from '@/lib/toast'

import {
  categoriesQuery,
  type Category,
  FAQ_PATH,
  faqKey,
  request,
} from './api'
import { faqText } from './faq-text'

interface Row extends ArrangedRow {
  category: Category
}

/** The categories. What people change here is saved at once. Figma: CT-17 (263:106734). */
export function FaqSettings() {
  const locale = useLocale()
  const text = faqText(locale)
  const words = text.categories
  const client = useQueryClient()
  const inMenu = useMenuSwitch('faq', text.saveFailed)
  const { data, error, refetch } = useQuery(categoriesQuery)
  const languages = useQuery(siteLanguagesQuery).data ?? ['ko']
  const [asking, setAsking] = useState<
    { category: Category; what: 'change' | 'delete' } | { what: 'add' } | null
  >(null)
  const [busy, setBusy] = useState(false)
  const once = useMakeOnce<{ names: Names }>()

  const categories = data?.categories
  const called = ({ names }: Category) => nameOf(names, locale, languages[0])
  const close = () => setAsking(null)
  const reload = () => client.invalidateQueries({ queryKey: faqKey })

  const move = async ({ id }: Category, by: -1 | 1) => {
    if (busy) return
    setBusy(true)
    try {
      await request(`/categories/${id}/move`, 'POST', { up: by < 0 })
    } catch {
      showToast(text.saveFailed, 'error')
    }
    await reload()
    setBusy(false)
  }

  /** Answers what is wrong with the name, if something is. */
  const save = async (names: Names, category?: Category) => {
    try {
      await (category
        ? request(`/categories/${category.id}`, 'PATCH', {
            names: changedNames(category.names, names) ?? {},
          })
        : once.make(
            { names },
            {
              changed: changedFields,
              create: (wanted, number) =>
                request('/categories', 'POST', wanted, number),
              goOn: (id, changes) =>
                request(`/categories/${id}`, 'PATCH', {
                  names: {},
                  ...changes,
                }),
            },
          ))
    } catch (cause) {
      const code = cause instanceof ContentRequestError && cause.body.code
      if (code === 'DUPLICATE_CATEGORY') return words.taken
      showToast(text.saveFailed, 'error')
      return
    }
    await reload()
    showToast(category ? words.changed : words.added)
    close()
  }

  const remove = async ({ id }: Category) => {
    if (busy) return
    setBusy(true)
    let gone = true
    try {
      await request(`/categories/${id}`, 'DELETE')
      showToast(words.deleted)
    } catch (cause) {
      // Someone else may have been faster.
      gone = cause instanceof ContentRequestError && cause.status === 404
      if (!gone) showToast(text.deleteFailed, 'error')
    }
    const after = beside(categories?.map((one) => one.id) ?? [], id)
    await reload()
    setBusy(false)
    close()
    if (gone) {
      focusFirst([
        `#category-row-${after}`,
        `#category-card-${after}`,
        '[data-add="category"]',
      ])
    }
  }

  const addButton = (
    <Button
      data-add="category"
      icon={<PlusIcon aria-hidden="true" size={20} />}
      onClick={() => {
        once.forget()
        setAsking({ what: 'add' })
      }}
    >
      {words.add}
    </Button>
  )
  const edited = asking?.what === 'change' ? asking.category : undefined

  return (
    <PageBody
      action={addButton}
      back={{ href: FAQ_PATH, label: text.back }}
      title={text.settings}
    >
      <MenuCard inMenu={inMenu} />
      <ArrangedList<Row>
        actionsOf={({ category }) => [
          {
            icon: <PencilSimpleIcon size={20} />,
            label: words.change,
            onSelect: () => setAsking({ category, what: 'change' }),
          },
          {
            danger: true,
            icon: <TrashIcon size={20} />,
            label: text.delete,
            onSelect: () => setAsking({ category, what: 'delete' }),
          },
        ]}
        columns={{ count: words.column, name: text.category.label }}
        empty={
          <ListMessage icon={<FolderIcon size={24} />} title={words.empty}>
            {addButton}
          </ListMessage>
        }
        failed={Boolean(error && !data)}
        help={categories?.length === 0 ? words.helpEmpty : words.help}
        id="category"
        onMove={({ category }, by) => void move(category, by)}
        onRetry={() => void refetch()}
        rows={categories?.map((category) => ({
          category,
          count: {
            alone: words.questionsOf(category.questions),
            column: words.questions(category.questions),
          },
          id: category.id,
          name: called(category),
          note: otherNames(category.names, languages, called(category)),
        }))}
        text={{ ...text, failed: words.failed }}
        title={words.title}
      />
      {(asking?.what === 'add' || edited) && (
        <NamesDialog
          languages={languages}
          names={edited?.names}
          onClose={close}
          onSave={(names) => save(names, edited)}
          taken={(categories ?? [])
            .filter((one) => one !== edited)
            .map(({ names }) => names[languages[0]] ?? '')}
          text={{
            ...words,
            cancel: text.cancel,
            confirm: edited ? text.save : words.confirm,
            title: edited ? words.change : words.add,
          }}
        />
      )}
      {asking?.what === 'delete' && (
        <Question
          busy={busy}
          cancel={text.cancel}
          confirm={text.delete}
          danger
          onClose={close}
          onConfirm={() => void remove(asking.category)}
          title={words.deleteTitle}
        >
          <NameList more={String} names={[called(asking.category)]} />
          <Text color="$text" typography="body" wordBreak="keep-all">
            {words.deleteText(asking.category.questions)}
          </Text>
        </Question>
      )}
    </PageBody>
  )
}
