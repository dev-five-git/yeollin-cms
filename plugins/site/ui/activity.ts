import { nativeName } from '@/lib/content-edit'
import type {
  PluginActivity,
  SettingChange,
  SettingNote,
} from '@/lib/plugin-parts'

import type { SiteLanguage } from './language-draft'

const TEXT = {
  en: {
    added: 'Language added',
    missing: {
      defaultLanguage: 'Default language',
      empty: 'Entry without a text',
    } as Record<string, string>,
    missingLabel: 'Without a translation',
    order: 'Order of the languages',
    private: 'Private',
    public: 'Public',
    removed: 'Language deleted',
  },
  ko: {
    added: '언어 추가',
    missing: {
      defaultLanguage: '기본 언어 내용',
      empty: '비어 있는 것',
    } as Record<string, string>,
    missingLabel: '번역이 없을 때',
    order: '언어 순서',
    private: '비공개',
    public: '공개',
    removed: '언어 삭제',
  },
}
type Text = (typeof TEXT)['ko']

/** Which languages came and went, and which the site shows from now on. */
const languageNotes =
  (text: Text) =>
  ({ after, before }: SettingChange): SettingNote[] => {
    const [old, now] = [before, after].map(
      (languages) =>
        new Map(
          ((languages ?? []) as SiteLanguage[]).map((language) => [
            language.code,
            language.public,
          ]),
        ),
    )
    const names = (codes: string[]) => codes.map(nativeName).join(', ')
    const added = [...now.keys()].filter((code) => !old.has(code))
    const removed = [...old.keys()].filter((code) => !now.has(code))
    const state = (shown?: boolean) => (shown ? text.public : text.private)
    const notes = [
      ...(added.length ? [{ label: text.added, value: names(added) }] : []),
      ...(removed.length
        ? [{ label: text.removed, value: names(removed) }]
        : []),
      ...[...now]
        .filter(([code, shown]) => old.has(code) && old.get(code) !== shown)
        .map(([code, shown]) => ({
          label: nativeName(code),
          value: `${state(old.get(code))} → ${state(shown)}`,
        })),
    ]
    return notes.length ? notes : [{ label: text.order, value: '' }]
  }

const missingNotes =
  ({ missing, missingLabel }: Text) =>
  ({ after, before }: SettingChange): SettingNote[] => [
    {
      label: missingLabel,
      value: `${missing[String(before)]} → ${missing[String(after)]}`,
    },
  ]

export const activity: PluginActivity = {
  settings: (locale) =>
    locale === 'ko'
      ? {
          adminName: { label: '관리자 이름' },
          defaultLocale: { label: '기본 언어' },
          languages: { label: '언어', notes: languageNotes(TEXT.ko) },
          logoDark: { label: '어두운 배경용 로고' },
          logoLight: { label: '밝은 배경용 로고' },
          missingTranslation: {
            label: '번역이 없을 때',
            notes: missingNotes(TEXT.ko),
          },
          name: { label: '사이트 이름' },
          timeZone: { label: '시간대' },
        }
      : {
          adminName: { label: 'Name of the admin' },
          defaultLocale: { label: 'Default language' },
          languages: { label: 'Languages', notes: languageNotes(TEXT.en) },
          logoDark: { label: 'Logo for dark backgrounds' },
          logoLight: { label: 'Logo for light backgrounds' },
          missingTranslation: {
            label: 'Without a translation',
            notes: missingNotes(TEXT.en),
          },
          name: { label: 'Site name' },
          timeZone: { label: 'Time zone' },
        },
  // The title of the plugin already says that these are settings.
  settingsOf: { en: 'Site', ko: '사이트' },
}
