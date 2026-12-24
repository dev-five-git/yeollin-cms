import { type DemoEntry, newEntry } from '@/lib/demo-content'

const ME = 'admin'
const IMAGE = 'media:11111111111111111111111111111111'

export const written = (
  excerpt: string,
  html: string,
  image = '',
  alt = '',
) => ({
  body: { html },
  excerpt,
  heroAlt: alt,
  heroImage: image || null,
})

/** One page for each state that the list and the editor can show. */
export function demoEntries(): DemoEntry[] {
  return [
    {
      ...newEntry(
        'pages',
        'page-about',
        '기관 소개',
        'about',
        written(
          '한빛문화재단이 하는 일을 소개합니다.',
          '<h2>함께 만드는 문화</h2><p>한빛문화재단은 <strong>누구나 문화를 누리는 지역</strong>을 만듭니다.</p><ul><li><p>전시와 공연</p></li><li><p>어린이 문화 교실</p></li><li><p>지역 예술인 지원</p></li></ul><blockquote><p>문화는 가까이 있을 때 힘이 됩니다.</p></blockquote>',
          IMAGE,
          '한빛문화재단 본관 전경',
        ),
        '2026-08-28T01:00:00.000Z',
      ),
      firstPublishedAt: '2026-08-29T02:00:00.000Z',
      firstPublishedBy: ME,
      oldSlugs: [{ slug: 'intro', usedUntil: '2026-08-30T05:00:00.000Z' }],
      publishedAt: '2026-08-29T02:00:00.000Z',
      status: 'published',
      textChangedAt: '2026-09-01T04:18:00.000Z',
      textRevision: 2,
      translations: {
        en: {
          complete: true,
          fields: written(
            'What the Hanbit Foundation does.',
            '<h2>Culture we make together</h2><p>The Hanbit Foundation brings <strong>culture to everyone</strong> in the region.</p>',
            IMAGE,
            'Main building of the Hanbit Foundation',
          ),
          revision: 1,
          sourceRevision: 1,
          title: 'About us',
          updatedAt: '2026-08-29T01:30:00.000Z',
          updatedBy: 'editor',
        },
      },
      updatedAt: '2026-09-01T04:18:00.000Z',
    },
    {
      ...newEntry(
        'pages',
        'page-visit',
        '오시는 길',
        'visit',
        written(
          '관람 시간과 교통편을 안내합니다.',
          '<h2>관람 시간</h2><table><tbody><tr><th><p>구분</p></th><th><p>시간</p></th></tr><tr><td><p>전시실</p></td><td><p>10:00~18:00</p></td></tr><tr><td><p>공연장</p></td><td><p>공연 1시간 전부터</p></td></tr></tbody></table><p>월요일은 쉽니다.</p>',
        ),
        '2026-08-29T06:00:00.000Z',
      ),
      firstPublishedAt: '2026-08-31T02:00:00.000Z',
      firstPublishedBy: 'editor',
      publishedAt: '2026-08-31T02:00:00.000Z',
      status: 'published',
      translations: {
        en: {
          complete: true,
          fields: written(
            'Opening hours and directions.',
            '<h2>Opening hours</h2><p>10:00 to 18:00. Closed on Mondays.</p>',
          ),
          revision: 1,
          sourceRevision: 1,
          title: 'Visit us',
          updatedAt: '2026-08-31T01:40:00.000Z',
          updatedBy: 'editor',
        },
      },
      updatedAt: '2026-08-31T02:00:00.000Z',
      updatedBy: 'editor',
    },
    newEntry(
      'pages',
      'page-careers',
      '채용 안내',
      'careers',
      written('함께 일할 분을 찾습니다.', '', IMAGE),
      '2026-08-30T08:15:00.000Z',
    ),
  ]
}
