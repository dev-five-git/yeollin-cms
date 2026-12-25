'use client'

import { Flex, Text } from '@devup-ui/react'
import { PlusIcon } from '@phosphor-icons/react/dist/ssr/Plus'
import { useQuery, useQueryClient } from '@tanstack/react-query'
import { useState } from 'react'

import { Button } from '@/components/common/Button'
import { Card } from '@/components/common/Card'
import { RadioGroup } from '@/components/common/RadioGroup'
import { usePlugins } from '@/components/layout/build-context'
import { pluginText } from '@/components/settings/plugin-text'
import { savedNotice } from '@/components/settings/saved-notice'
import { SettingsBody } from '@/components/settings/SettingsBody'
import { contentKey } from '@/lib/content'
import { nativeName } from '@/lib/content-edit'
import { type Locale, useLocale } from '@/lib/locale'
import { OVERVIEW_KEY } from '@/lib/overview'
import { SettingsError } from '@/lib/settings'
import { siteQuery } from '@/lib/site'
import { showToast } from '@/lib/toast'
import { parts } from '@/plugin-parts/menu'

import { AddLanguage } from './AddLanguage'
import {
  type LanguagesProgress,
  languagesProgressQuery,
  saveSiteSettings,
  siteSettingsQuery,
} from './api'
import {
  draftOf,
  type LanguageDraft,
  type MissingTranslation,
  savedForm,
  type SiteLanguage,
} from './language-draft'
import { LanguageDialog, type LanguageQuestion } from './LanguageDialog'
import { LanguageRows } from './LanguageRows'
import { languagesText } from './languages-text'

/** A question together with what a yes does. */
interface Asked {
  apply: () => void
  question: LanguageQuestion
}

/**
 * What the plugins of the build have with a name in every language. Categories of one
 * plugin go without saying where another one has categories of any kind.
 */
const namedIn = (locale: Locale) => {
  const names = Object.values(parts).flatMap(({ named = [] }) =>
    named.map((name) => name[locale]),
  )
  return [...new Set(names)].filter(
    (name) => !names.some((other) => name.endsWith(` ${other}`)),
  )
}

/** Languages of the content, and which of them the site shows. Figma: SI-03 (10:18305). */
export function Languages() {
  const locale = useLocale()
  const text = languagesText(locale)
  const words = pluginText(locale)
  const client = useQueryClient()
  const plugins = usePlugins()
  const settings = useQuery(siteSettingsQuery)
  const progress = useQuery(languagesProgressQuery)
  // Nothing until someone changes something.
  const [edited, setEdited] = useState<LanguageDraft>()
  const [asked, setAsked] = useState<Asked>()
  const [adding, setAdding] = useState(false)
  const [saving, setSaving] = useState(false)

  const { data } = settings
  // Only what this page shows, so that nothing else counts as a change.
  const opened: LanguageDraft | undefined = data && {
    defaultLocale: data.defaultLocale,
    languages: data.languages,
    missingTranslation: data.missingTranslation,
  }
  const draft = edited ?? (opened && draftOf(opened))
  const changed =
    opened && JSON.stringify(draft) !== JSON.stringify(draftOf(opened))

  const change = (changes: Partial<LanguageDraft>) => {
    if (draft) setEdited({ ...draft, ...changes })
  }
  const setPublic = (code: string, shown: boolean, languages: SiteLanguage[]) =>
    languages.map((language) =>
      language.code === code ? { ...language, public: shown } : language,
    )
  const progressOf = (code: string, from = progress.data) =>
    from?.languages.find((language) => language.code === code)

  const completeOf = (code: string) => {
    const [any] = progress.data?.languages ?? []
    // Nothing is written yet in a language that the server does not name.
    const collections =
      progressOf(code)?.collections ??
      any?.collections.map((collection) => ({ ...collection, complete: 0 }))
    const used = collections?.filter(({ total }) => total > 0) ?? []
    // Kinds that nobody has written anything of say nothing, unless all are like that.
    return (used.length > 0 ? used : (collections ?? []).slice(0, 1)).map(
      ({ complete, label, labelKo, total }) =>
        text.collection((locale === 'ko' && labelKo) || label, complete, total),
    )
  }

  /** What keeps a language from becoming the default one, if anything does. */
  const obstacle = (
    code: string,
    now: LanguagesProgress,
  ): LanguageQuestion | undefined => {
    const language = progressOf(code, now)
    const everything = now.languages[0]?.collections ?? []
    const inTrash = language ? language.incompleteInTrash : now.entriesInTrash
    const left = language
      ? language.incomplete
      : everything.reduce((sum, { total }) => sum + total, 0)
    if (left + inTrash === 0) return undefined
    const [first] =
      language?.collections.filter(({ incomplete }) => incomplete > 0) ??
      everything.filter(({ total }) => total > 0)
    const collection = plugins
      .flatMap(({ collections = [] }) => collections)
      .find(({ name }) => name === first?.name)
    const trash = plugins.find((plugin) => plugin.restores_trash)
    // The list can only look for languages that are saved.
    const known =
      opened && draftOf(opened).languages.some((own) => own.code === code)
    return {
      href:
        left === 0
          ? `/${trash?.name}`
          : `${collection?.pagePath}${known ? `?incomplete=${code}` : ''}`,
      inTrash,
      kind: 'blocked',
      name: nativeName(code),
      total: left + inTrash,
    }
  }

  const askDefault = async (code: string) => {
    if (!draft || !opened || code === draft.defaultLocale) return
    const saved = draftOf(opened).languages.find((own) => own.code === code)
    if (code === opened.defaultLocale) {
      // Back to how it is, so the other one need not become public either.
      const left = draftOf(opened).languages.find(
        (own) => own.code === draft.defaultLocale,
      )
      change({
        defaultLocale: code,
        languages: setPublic(
          draft.defaultLocale,
          left?.public ?? false,
          draft.languages,
        ),
      })
      return
    }
    let now: LanguagesProgress
    try {
      now = await client.fetchQuery(languagesProgressQuery)
    } catch {
      showToast(words.failed, 'error')
      return
    }
    const question = obstacle(code, now)
    if (question) return setAsked({ apply: () => {}, question })
    const isPublic = draft.languages.some(
      (own) => own.code === code && own.public,
    )
    setAsked({
      apply: () =>
        change({
          defaultLocale: code,
          languages: setPublic(
            code,
            true,
            setPublic(draft.defaultLocale, true, draft.languages),
          ),
        }),
      question: {
        // The server knows nothing yet of a language that is not saved.
        fills:
          now.lacking.includes(code) || !progressOf(code, now)
            ? { from: nativeName(opened.defaultLocale), named: namedIn(locale) }
            : undefined,
        from: nativeName(draft.defaultLocale),
        kind: 'switch',
        name: nativeName(code),
        published:
          isPublic && saved?.public
            ? undefined
            : (progressOf(code, now)?.published ?? 0),
      },
    })
  }

  const askPublic = ({ code }: SiteLanguage, shown: boolean) => {
    if (!draft || !opened) return
    const apply = () =>
      change({ languages: setPublic(code, shown, draft.languages) })
    // Nothing leaves the site if the language is not there yet.
    const onSite = draftOf(opened).languages.some(
      (own) => own.code === code && own.public,
    )
    if (shown || !onSite) return apply()
    setAsked({ apply, question: { kind: 'hide', name: nativeName(code) } })
  }

  const askRemove = (code: string) => {
    if (!draft) return
    const apply = () =>
      change({ languages: draft.languages.filter((own) => own.code !== code) })
    const count = progressOf(code)?.written ?? 0
    if (count === 0) return apply()
    const name = nativeName(code)
    setAsked({
      apply,
      question: { count, kind: 'remove', name, row: `${name} (${code})` },
    })
  }

  const save = async () => {
    if (saving || !draft || !opened) return
    setSaving(true)
    try {
      const { others, settings: saved } = await saveSiteSettings(
        opened,
        savedForm(draft, opened),
      )
      client.setQueryData(siteSettingsQuery.queryKey, saved)
      setEdited(undefined)
      showToast(savedNotice(locale, others))
      // Lists and editors have a tab or a mark for each language.
      void client.invalidateQueries({ queryKey: siteQuery.queryKey })
      void client.invalidateQueries({ queryKey: OVERVIEW_KEY })
      // Names all over the admin have taken over what they lacked.
      if (saved.defaultLocale !== opened.defaultLocale) {
        void client.invalidateQueries()
      }
      client.removeQueries({ queryKey: contentKey, type: 'inactive' })
    } catch (cause) {
      const now =
        cause instanceof SettingsError &&
        cause.code === 'DEFAULT_LANGUAGE_INCOMPLETE'
          ? await client
              .fetchQuery(languagesProgressQuery)
              .catch(() => undefined)
          : undefined
      const question = now && obstacle(draft.defaultLocale, now)
      if (question) setAsked({ apply: () => {}, question })
      else showToast(words.saveFailed, 'error')
    }
    void progress.refetch()
    setSaving(false)
  }

  return (
    <SettingsBody
      action={
        draft && (
          <Button
            icon={
              <Flex color="$caption">
                <PlusIcon aria-hidden="true" size={20} />
              </Flex>
            }
            onClick={() => setAdding(true)}
            variant="secondary"
          >
            {text.add}
          </Button>
        )
      }
      changed={Boolean(changed)}
      failed={Boolean(
        (settings.error && !data) || (progress.error && !progress.data),
      )}
      inMenu
      onRetry={() => {
        void settings.refetch()
        void progress.refetch()
      }}
      onSave={() => void save()}
      ready={Boolean(draft && progress.data)}
      saving={saving}
      title={text.title}
    >
      {draft && (
        <>
          <Card title={text.languages}>
            <LanguageRows
              completeOf={completeOf}
              draft={draft}
              onDefault={(code) => void askDefault(code)}
              onPublic={askPublic}
              onRemove={askRemove}
              text={text}
            />
          </Card>
          {draft.languages.length > 1 && (
            <Card gap="12px" title={text.missing.title}>
              <RadioGroup<MissingTranslation>
                describedBy="missing-note"
                label={text.missing.title}
                name="missing-translation"
                onChange={(missingTranslation) =>
                  change({ missingTranslation })
                }
                options={[
                  {
                    label: text.missing.defaultLanguage,
                    value: 'defaultLanguage',
                  },
                  { label: text.missing.empty, value: 'empty' },
                ]}
                value={draft.missingTranslation}
                vertical
              />
              <Text
                color="$caption"
                id="missing-note"
                typography="caption"
                wordBreak="keep-all"
              >
                {text.missing.note}
              </Text>
            </Card>
          )}
        </>
      )}
      {adding && draft && (
        <AddLanguage
          onAdd={(code) =>
            change({
              languages: [...draft.languages, { code, public: false }],
            })
          }
          onClose={() => setAdding(false)}
          taken={draft.languages.map(({ code }) => code)}
          text={text}
        />
      )}
      {asked && draft && (
        <LanguageDialog
          onClose={() => setAsked(undefined)}
          onConfirm={asked.apply}
          question={asked.question}
          standsIn={draft.missingTranslation === 'defaultLanguage'}
          text={text}
        />
      )}
    </SettingsBody>
  )
}
