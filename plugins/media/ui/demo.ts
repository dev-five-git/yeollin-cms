import { daysAgo, DEMO_USER, type DemoDeleted, json, pageOf } from '@/lib/demo'
import type { PluginDemo } from '@/lib/plugin-parts'

import type { MediaItem, MediaSettings } from './api'

const KIND = 'media'

const PDF = `%PDF-1.4
1 0 obj<</Type/Catalog/Pages 2 0 R>>endobj
2 0 obj<</Type/Pages/Kids[3 0 R]/Count 1>>endobj
3 0 obj<</Type/Page/Parent 2 0 R/MediaBox[0 0 595 842]/Contents 4 0 R/Resources<</Font<</F1 5 0 R>>>>>>endobj
4 0 obj<</Length 49>>stream
BT /F1 24 Tf 72 720 Td (Yeollin CMS demo file) Tj ET
endstream endobj
5 0 obj<</Type/Font/Subtype/Type1/BaseFont/Helvetica>>endobj
trailer<</Root 1 0 R>>`

/** An address that opens in a new tab, which `data:` does not. */
const fileOf = (content: string, type: string) =>
  URL.createObjectURL(new Blob([content], { type }))

const picture = (label: string, start: string, end: string) =>
  fileOf(
    `<svg xmlns="http://www.w3.org/2000/svg" width="960" height="640" viewBox="0 0 960 640"><defs><linearGradient id="g" x1="0" y1="0" x2="1" y2="1"><stop stop-color="${start}"/><stop offset="1" stop-color="${end}"/></linearGradient></defs><rect width="960" height="640" rx="48" fill="url(#g)"/><circle cx="760" cy="150" r="110" fill="white" opacity=".16"/><circle cx="170" cy="520" r="180" fill="white" opacity=".1"/><text x="64" y="560" fill="white" font-family="system-ui,sans-serif" font-size="54" font-weight="700">${label}</text></svg>`,
    'image/svg+xml',
  )

const GRAY = `data:image/svg+xml,${encodeURIComponent('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 3 2"><rect width="3" height="2" fill="#94a3b8"/></svg>')}`

const item = (
  digit: string,
  originalName: string,
  mimeType: string,
  sizeBytes: number,
  createdAt: string,
  url: string,
  altText = '',
): MediaItem => ({
  altText,
  createdAt,
  id: digit.repeat(32),
  mimeType,
  originalName,
  reference: `media:${digit.repeat(32)}`,
  sizeBytes,
  uploadedBy: ['1', '3', '4', '5'].includes(digit) ? 'admin' : 'editor',
  url,
})

const library = () => [
  item(
    '1',
    '본관 전경.jpg',
    'image/jpeg',
    1_258_291,
    '2026-08-31T23:10:00.000Z',
    picture('OPEN CMS', '#0070f3', '#7c3aed'),
    '한빛문화재단 본관 건물 정면',
  ),
  item(
    '2',
    '전시실 2층.jpg',
    'image/jpeg',
    1_003_520,
    '2026-08-30T07:40:00.000Z',
    picture('GALLERY', '#0f766e', '#06b6d4'),
  ),
  item(
    '3',
    '2026 사업계획서.pdf',
    'application/pdf',
    3_565_158,
    '2026-08-28T02:00:00.000Z',
    fileOf(PDF, 'application/pdf'),
  ),
  item(
    '4',
    '방문 신청서.hwpx',
    'application/hwp+zip',
    98_304,
    '2026-08-27T02:00:00.000Z',
    fileOf('Yeollin CMS demo file', 'application/hwp+zip'),
  ),
  item(
    '5',
    '행사 포스터.png',
    'image/png',
    2_726_297,
    '2026-08-25T02:00:00.000Z',
    picture('FESTIVAL', '#b45309', '#db2777'),
  ),
]

let files: MediaItem[] = []

/** The demo has no server that could answer an `<img>`. */
export const demoAddress = (reference: string) =>
  files.find((file) => file.reference === reference)?.url ?? ''

export const demo: PluginDemo = (server) => {
  files = library()

  const discard = (
    file: MediaItem,
    deletedAt: string,
    deletedBy: string,
  ): DemoDeleted => ({
    deletedAt,
    deletedBy,
    id: file.id,
    kind: KIND,
    name: file.originalName,
    restore: () => {
      files.unshift(file)
      return undefined
    },
    sizeBytes: file.sizeBytes,
  })
  const deleted = (digit: string, name: string, days: number) =>
    discard(
      item(digit, name, 'image/png', 482_000, daysAgo(days + 60), GRAY),
      daysAgo(days),
      'editor',
    )
  server.deleted.push(
    deleted('a', '행사 포스터 시안.png', 3),
    deleted('b', '옛 로고.png', 28),
  )

  const usage = () => {
    const bytes = server.deleted.reduce(
      (sum, { sizeBytes = 0 }) => sum + sizeBytes,
      0,
    )
    const megabytes = Math.round(bytes / 104_857.6) / 10
    return {
      note:
        bytes && server.keepsDeleted()
          ? {
              en: `Includes ${megabytes} MB in the trash`,
              ko: `휴지통 ${megabytes}MB 포함`,
            }
          : null,
      value: 1.2,
    }
  }

  return {
    answer: ({ body, file, method, path, url }) => {
      const settings = server.settings.media as unknown as MediaSettings
      if (path === '/api/media/rules' && method === 'GET') {
        return json({ altTextRequired: settings.altTextRequired })
      }
      if (path === '/api/media' && method === 'GET') {
        const search = (url.searchParams.get('search') ?? '').toLowerCase()
        const kind = url.searchParams.get('kind')
        const found = files.filter(
          ({ mimeType, originalName }) =>
            originalName.toLowerCase().includes(search) &&
            (!kind || mimeType.startsWith('image/') === (kind === 'image')),
        )
        const { items, page, pageSize } = pageOf(found, url, 24)
        return json({
          maxDocumentMegabytes: settings.maxDocumentMegabytes,
          maxUploadMegabytes: settings.maxUploadMegabytes,
          media: items,
          page,
          pageSize,
          total: found.length,
          totalBytes: found.reduce((sum, { sizeBytes }) => sum + sizeBytes, 0),
        })
      }
      if (path === '/api/media' && method === 'POST') {
        if (!file) return json({ error: 'No file.' }, 400)
        const id = String(server.next()).padStart(32, '0')
        const added = {
          altText: '',
          createdAt: new Date().toISOString(),
          id,
          // Few computers know the type of this one.
          mimeType: file.type || 'application/vnd.hancom.hwp',
          originalName: file.name,
          reference: `media:${id}`,
          sizeBytes: file.size,
          uploadedBy: DEMO_USER,
          url: URL.createObjectURL(file),
        }
        files.unshift(added)
        return json(added)
      }
      const [, id, uses] = path.match(/^\/api\/media\/([^/]+)(\/uses)?$/) ?? []
      if (!id || id === 'settings') return null
      const found = files.find((entry) => entry.id === id)
      if (!found) return json({ error: 'Media not found.' }, 404)
      if (uses) {
        return json({
          uses: server
            .documents()
            .filter(({ text, translations }) =>
              `${text}${translations}`.includes(found.reference),
            )
            .map(({ collection, id, title }) => ({ collection, id, title })),
        })
      }
      if (method === 'GET') return json(found)
      if (method === 'PATCH') return json(Object.assign(found, body))
      if (method !== 'DELETE') return null
      files = files.filter((entry) => entry !== found)
      server.deleted.unshift(discard(found, daysAgo(0), DEMO_USER))
      return json({ deletedId: found.id, success: true })
    },
    records: [
      {
        action: 'settingsChanged',
        actor: 'admin',
        hours: 5,
        kind: 'change',
        name: 'settings.changed',
        payload: {
          changes: [{ after: 30, before: 20, key: 'maxDocumentMegabytes' }],
          plugin: 'media',
        },
      },
      {
        action: 'settingsChanged',
        actor: 'admin',
        hours: 19,
        kind: 'change',
        name: 'settings.changed',
        payload: {
          changes: [{ after: false, before: true, key: 'altTextRequired' }],
          plugin: 'media',
        },
      },
      {
        action: 'uploaded',
        actor: 'seojun',
        hours: 22,
        kind: 'change',
        name: 'media.uploaded',
        payload: { media: { originalName: '본관 전경.jpg' } },
      },
    ],
    settings: {
      altTextRequired: true,
      maxDocumentMegabytes: 20,
      maxUploadMegabytes: 5,
    },
    trashKinds: [{ name: KIND, title: { en: 'Media', ko: '미디어' } }],
    widgets: [
      {
        data: usage,
        id: 'media.usage',
        path: '/media',
        title: { en: 'Media storage', ko: '미디어 사용량' },
        unit: { en: 'GB', ko: 'GB' },
      },
    ],
  }
}
