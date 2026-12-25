import { daysAgo, json } from '@/lib/demo'
import { swap } from '@/lib/demo-entries'
import { demoDay as day, demoShown } from '@/lib/demo-shown'
import type { PluginDemo } from '@/lib/plugin-parts'

import type { BannerFields, Position } from './api'

const image = (digit: number) => `media:${String(digit).repeat(32)}`
const plain = (
  alt: string,
  link: string,
  images: Partial<BannerFields> = { image: image(1) },
): BannerFields => ({
  alt,
  image: null,
  link,
  mobileImage: null,
  newWindow: false,
  ...images,
})

export const demo: PluginDemo = (server) => {
  const positions: Omit<Position, 'banners' | 'inTrash'>[] = [
    { id: 'position-main-top', name: '메인 상단', slug: 'main-top' },
    { id: 'position-main-middle', name: '메인 중간', slug: 'main-middle' },
    { id: 'position-sub', name: '하위 페이지', slug: 'sub' },
  ]
  const [top, middle, sub] = positions.map(({ id }) => ({ positionId: id }))
  const banners = demoShown<BannerFields, { positionId: string }>(server, {
    begin: ({ fields }) => ({ fields: { ...fields, alt: '' }, title: '' }),
    collection: 'banners',
    group: ({ positionId }) => positionId,
    isWritten: ({ fields }) =>
      Boolean((fields.image ?? fields.mobileImage) && fields.alt.trim()),
    label: { en: 'Banners', ko: '배너' },
    named: 'name',
    ownOf: ({ positionId }) =>
      positionId ? { positionId: String(positionId) } : {},
    restoredNote: {
      en: 'Restored the banner {name}. It is not on the site until someone shows it again.',
      ko: '{name} 배너를 복원했습니다. 노출은 끝난 상태라 [다시 노출]을 눌러야 사이트에 보입니다.',
    },
    severalNote: {
      en: 'Banners are not on the site until someone shows them again.',
      ko: '배너는 노출이 끝난 상태로 돌아왔습니다. [다시 노출]을 눌러야 사이트에 보입니다.',
    },
    source: ({ fields: { newWindow: _, ...fields } }) => fields,
    words: ({ alt, link }) => `${alt} ${link}`,
  })
  const { make, refused } = banners
  const english = (fields: BannerFields, alt: string) => ({
    fields: { ...fields, alt },
  })
  const festival = plain(
    '11월 8~9일 시민 문화 축제, 한빛문화재단 앞마당',
    '/news/festival-2026',
    { image: image(1), mobileImage: image(2) },
  )
  const sea = plain('특별전 바다의 기억, 본관 2층 전시실', '/exhibitions/sea', {
    image: image(2),
  })
  const summer = plain('여름 특별전 안내', '/exhibitions/summer')
  banners.fill([
    make(
      'banner-festival',
      '시민 문화 축제',
      [day(-6), day(14)],
      festival,
      top,
      { ...english(festival, ''), complete: false },
    ),
    make(
      'banner-sea',
      '특별전 «바다의 기억»',
      [day(-25), null],
      sea,
      top,
      english(sea, 'Memories of the Sea, a special exhibition'),
    ),
    make(
      'banner-holiday',
      '연말 휴관 안내',
      [day(20), day(38)],
      plain('연말 휴관 안내', '/notice/holiday'),
      top,
    ),
    make(
      'banner-summer',
      '여름 특별전',
      [day(-120), day(-60)],
      summer,
      top,
      english(summer, 'Summer exhibition'),
    ),
    make(
      'banner-support',
      '후원 안내',
      [day(-90), null],
      plain('한빛문화재단 후원 안내', '/support'),
      middle,
    ),
    {
      ...make(
        'banner-newsletter',
        '소식지 구독',
        [day(-40), day(30)],
        plain('소식지 구독 신청', '/newsletter'),
        middle,
      ),
      stopped: { at: daysAgo(2), by: 'editor', restored: false },
    },
    make(
      'banner-visit',
      '관람 예약',
      [day(-200), null],
      plain('관람 예약하기', '/visit'),
      sub,
    ),
  ])
  const deleted = make(
    'trash-banner',
    '봄 음악회',
    [day(-30), day(20)],
    plain('봄 음악회 안내', '/concerts/spring'),
    middle,
  )
  server.deleted.push(banners.discard(deleted, daysAgo(4), 'editor'))

  /** Where banners have been, by ID, for those in the trash. */
  const places = new Map([[deleted.id, middle.positionId]])
  const countOf = (position: Omit<Position, 'banners' | 'inTrash'>) => {
    for (const { id, positionId } of banners.items()) places.set(id, positionId)
    return {
      ...position,
      banners: banners
        .items()
        .filter(({ positionId }) => positionId === position.id).length,
      // Someone may have deleted it for good.
      inTrash: server.deleted.filter(({ id }) => places.get(id) === position.id)
        .length,
    }
  }
  const allPositions = () => json({ positions: positions.map(countOf) })

  const answerPositions = (
    [id, action]: string[],
    method: string,
    body: Record<string, unknown>,
    incomplete: string | null,
  ) => {
    if (!id) {
      if (method === 'GET' && incomplete) {
        const unfinished = banners
          .items()
          .filter((banner) => banners.isIncomplete(banner, incomplete))
          .map(({ positionId }) => positionId)
        return json({
          positions: positions
            .filter((position) => unfinished.includes(position.id))
            .map(countOf),
        })
      }
      if (method === 'GET') return allPositions()
      if (positions.some(({ slug }) => slug === body.slug)) {
        return refused('DUPLICATE_SLUG')
      }
      const position = {
        id: `position-${server.next()}`,
        name: String(body.name).trim(),
        slug: String(body.slug),
      }
      positions.push(position)
      return json(countOf(position))
    }
    const position = positions.find((one) => one.id === id)
    if (!position) return refused('UNKNOWN_POSITION', 404)
    if (action === 'move') {
      const beside = positions.indexOf(position) + (body.up ? -1 : 1)
      swap(positions, position, positions[beside])
      return allPositions()
    }
    if (method === 'DELETE') {
      const { banners: used, inTrash: kept } = countOf(position)
      if (used + kept > 0) return refused('POSITION_IN_USE')
      if (positions.length === 1) return refused('LAST_POSITION')
      positions.splice(positions.indexOf(position), 1)
      return json({ deletedId: id })
    }
    position.name = String(body.name).trim()
    return json(countOf(position))
  }

  return {
    ...banners.answers,
    answer: (request) => {
      const { body, method, path, url } = request
      if (!/^\/api\/banners(\/|$)/.test(path)) return
      if (path.split('/')[3] === 'positions') {
        return answerPositions(
          path.split('/').slice(4),
          method,
          body,
          url.searchParams.get('incomplete'),
        )
      }
      // Before one of them can go.
      positions.forEach(countOf)
      const position = url.searchParams.get('position')
      return banners.answer(request, {
        only: ({ positionId }) => positionId === position,
      })
    },
    records: [
      {
        action: 'unpublished',
        actor: 'editor',
        hours: 48,
        kind: 'change',
        name: 'content.unpublished',
        payload: {
          content: {
            collection: 'banners',
            own: { address: { position: 'main-middle' } },
            title: '소식지 구독',
          },
        },
      },
    ],
  }
}
