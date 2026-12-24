import { json, pageOf } from '@/lib/demo'
import type { DemoDocument, PluginDemo } from '@/lib/plugin-parts'

import { longEnough, type SearchResult } from './api'

const LENGTH = 100
const BEFORE = 30

/** Some of the text around the first of the words, as the server cuts it. */
function excerptOf(text: string, words: string[]) {
  const places = words
    .map((word) => text.toLowerCase().indexOf(word))
    .filter((place) => place >= 0)
  const found = places.length ? Math.min(...places) : 0
  const cut = Math.max(0, found - BEFORE)
  const space = text.indexOf(' ', cut)
  const start = cut > 0 ? Math.min(space < 0 ? cut : space + 1, found) : 0
  const last = text.lastIndexOf(' ', start + LENGTH)
  const end =
    start + LENGTH >= text.length
      ? text.length
      : last > start + LENGTH / 2
        ? last
        : start + LENGTH
  return `${start > 0 ? '…' : ''}${text.slice(start, end)}${end < text.length ? '…' : ''}`
}

const has = (text: string, words: string[]) =>
  words.every((word) => text.toLowerCase().includes(word))

export const demo: PluginDemo = (server) => ({
  answer: ({ method, path, url }) => {
    if (path !== '/api/search' || method !== 'GET') return null
    const read = (name: string) => url.searchParams.get(name) ?? ''
    if (!longEnough(read('q').trim())) {
      return json({ code: 'BAD_REQUEST' }, 400)
    }
    const words = read('q').trim().toLowerCase().split(/\s+/)
    const found = server
      .documents()
      .filter(({ status }) => !read('status') || status === read('status'))
      .flatMap(({ collection, id, status, texts, updatedAt }: DemoDocument) => {
        const fitting = texts.filter(
          ({ locale, text, title }) =>
            (!read('language') || locale === read('language')) &&
            has(`${title}\n${text}`, words),
        )
        if (fitting.length === 0) return []
        const [{ text, title }] = fitting
        const result: SearchResult = {
          collection,
          excerpt: excerptOf(text, words),
          id,
          languages: fitting.map(({ locale }) => locale),
          status,
          title,
          updatedAt,
        }
        return [{ inTitle: has(title, words), result }]
      })
      .sort(
        (a, b) =>
          Number(b.inTitle) - Number(a.inTitle) ||
          b.result.updatedAt.localeCompare(a.result.updatedAt),
      )
      .map(({ result }) => result)
    const { items, page, pageSize } = pageOf(found, url, 20)
    return json({ page, pageSize, results: items, total: found.length })
  },
})
