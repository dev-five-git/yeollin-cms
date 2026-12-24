import type { LanguageState } from '@/lib/content'
import type { ContentEdit } from '@/lib/content-edit'
import { daysAgo, DEMO_USER, type DemoDeleted, json, pageOf } from '@/lib/demo'
import type { PluginDemo } from '@/lib/plugin-parts'

import type { Banner, BannerFields, Position, Showing } from './api'

const KIND = 'content.banners'

interface Translation {
  complete: boolean
  fields: BannerFields
  revision: number
  sourceRevision: number
  updatedAt: string
  updatedBy: string
}

/** A banner with what the server works out of it left out. */
interface Stored extends Omit<Banner, 'languages' | 'showing'> {
  textChangedAt: string | null
  translations: Record<string, Translation>
}

const LANGUAGE = { en: 'Banner', ko: '배너' }
const BLANK: BannerFields = {
  alt: '',
  image: null,
  link: '',
  mobileImage: null,
  newWindow: false,
}
const image = (digit: number) => `media:${String(digit).repeat(32)}`
/** The day at the site, which is in Seoul. */
const day = (after: number) =>
  new Intl.DateTimeFormat('sv-SE', { timeZone: 'Asia/Seoul' }).format(
    Date.now() + after * 86_400_000,
  )
const next = (edit: ContentEdit, at: string): ContentEdit => ({
  editedAt: at,
  editedBy: DEMO_USER,
  revision: edit.revision + 1,
})
/** What translators work from. */
const source = ({ newWindow: _, ...fields }: BannerFields) =>
  JSON.stringify(fields)
const isWritten = ({ alt, image: wide, mobileImage }: BannerFields) =>
  Boolean((wide ?? mobileImage) && alt.trim())

export const demo: PluginDemo = (server) => {
  const positions: Omit<Position, 'banners' | 'inTrash'>[] = [
    { id: 'position-main-top', name: '메인 상단', slug: 'main-top' },
    { id: 'position-main-middle', name: '메인 중간', slug: 'main-middle' },
    { id: 'position-sub', name: '하위 페이지', slug: 'sub' },
  ]
  /** In the order in which visitors see them, whatever the position. */
  let banners: Stored[] = []

  const make = (
    id: string,
    name: string,
    positionId: string,
    [startsOn, endsOn]: [string, string | null],
    fields: Partial<BannerFields>,
    english?: Partial<Translation>,
  ): Stored => {
    const at = daysAgo(6)
    const written = { ...BLANK, ...fields }
    return {
      contentEdit: { editedAt: null, editedBy: null, revision: 0 },
      endsOn,
      fields: written,
      id,
      name,
      optionsEdit: { editedAt: null, editedBy: null, revision: 0 },
      positionId,
      sourceRevision: 0,
      startsOn,
      stopped: null,
      textChangedAt: null,
      translations: english
        ? {
            en: {
              complete: true,
              revision: 1,
              sourceRevision: 0,
              updatedAt: at,
              updatedBy: 'editor',
              ...english,
              fields: { ...written, ...english.fields },
            },
          }
        : {},
      updatedAt: at,
      updatedBy: DEMO_USER,
    }
  }
  const [top, middle, sub] = positions.map(({ id }) => id)
  const words = (alt: string) => ({ ...BLANK, alt })
  const english = (written: BannerFields, alt: string) => ({
    fields: { ...written, alt },
  })
  const festival = {
    ...words('11월 8~9일 시민 문화 축제, 한빛문화재단 앞마당'),
    image: image(1),
    link: '/news/festival-2026',
    mobileImage: image(2),
  }
  const sea = {
    ...words('특별전 바다의 기억, 본관 2층 전시실'),
    image: image(2),
    link: '/exhibitions/sea',
  }
  const summer = {
    ...words('여름 특별전 안내'),
    image: image(1),
    link: '/exhibitions/summer',
  }
  const plain = (alt: string, link: string) => ({
    ...words(alt),
    image: image(1),
    link,
  })
  banners = [
    make(
      'banner-festival',
      '시민 문화 축제',
      top,
      [day(-6), day(14)],
      festival,
      {
        ...english(festival, ''),
        complete: false,
      },
    ),
    make(
      'banner-sea',
      '특별전 «바다의 기억»',
      top,
      [day(-25), null],
      sea,
      english(sea, 'Memories of the Sea, a special exhibition'),
    ),
    make(
      'banner-holiday',
      '연말 휴관 안내',
      top,
      [day(20), day(38)],
      plain('연말 휴관 안내', '/notice/holiday'),
    ),
    make(
      'banner-summer',
      '여름 특별전',
      top,
      [day(-120), day(-60)],
      summer,
      english(summer, 'Summer exhibition'),
    ),
    make(
      'banner-support',
      '후원 안내',
      middle,
      [day(-90), null],
      plain('한빛문화재단 후원 안내', '/support'),
    ),
    {
      ...make(
        'banner-newsletter',
        '소식지 구독',
        middle,
        [day(-40), day(30)],
        plain('소식지 구독 신청', '/newsletter'),
      ),
      stopped: { at: daysAgo(2), by: 'editor', restored: false },
    },
    make(
      'banner-visit',
      '관람 예약',
      sub,
      [day(-200), null],
      plain('관람 예약하기', '/visit'),
    ),
  ]

  const languages = () => {
    const { defaultLocale, languages: others = [] } = (server.settings.site ??
      {}) as { defaultLocale?: string; languages?: { code: string }[] }
    return [
      ...new Set([defaultLocale ?? 'ko', ...others.map(({ code }) => code)]),
    ]
  }
  const showingOf = ({ endsOn, startsOn, stopped }: Stored): Showing =>
    stopped || (endsOn && endsOn < day(0))
      ? 'ended'
      : startsOn > day(0)
        ? 'planned'
        : 'shown'
  const stateOf = (banner: Stored, locale: string): LanguageState => {
    const known = banner.translations[locale]
    if (!known) return 'missing'
    if (!known.complete) return 'draft'
    return banner.sourceRevision > known.sourceRevision
      ? 'outdated'
      : 'complete'
  }
  const answerOf = (banner: Stored): Banner => {
    const { textChangedAt: _, translations: _others, ...shown } = banner
    return {
      ...shown,
      languages: languages().map((locale, index) => ({
        locale,
        state: index
          ? stateOf(banner, locale)
          : isWritten(banner.fields)
            ? 'complete'
            : 'draft',
      })),
      showing: showingOf(banner),
    }
  }
  const translationOf = (banner: Stored, locale: string) => {
    const known = banner.translations[locale]
    const state = stateOf(banner, locale)
    return {
      complete: known?.complete ?? false,
      fields: known?.fields ?? { ...banner.fields, alt: '' },
      locale,
      revision: known?.revision ?? 0,
      sourceRevision: banner.sourceRevision,
      state,
      textChangedAt: state === 'outdated' ? banner.textChangedAt : null,
      updatedAt: known?.updatedAt ?? null,
      updatedBy: known?.updatedBy ?? null,
    }
  }

  /** What is in the trash, by the ID of the banner. */
  const inTrash = new Map<string, string>()
  const discard = (
    banner: Stored,
    deletedAt: string,
    deletedBy: string,
  ): DemoDeleted => {
    inTrash.set(banner.id, banner.positionId)
    return {
      deletedAt,
      deletedBy,
      id: banner.id,
      kind: KIND,
      name: banner.name,
      restore: () => {
        inTrash.delete(banner.id)
        banners.push({
          ...banner,
          stopped: { at: daysAgo(0), by: DEMO_USER, restored: true },
        })
      },
    }
  }
  server.deleted.push(
    discard(
      make(
        'trash-banner',
        '봄 음악회',
        middle,
        [day(-30), day(20)],
        plain('봄 음악회 안내', '/concerts/spring'),
      ),
      daysAgo(4),
      'editor',
    ),
  )
  const countOf = (position: Omit<Position, 'banners' | 'inTrash'>) => ({
    ...position,
    banners: banners.filter(({ positionId }) => positionId === position.id)
      .length,
    // Someone may have deleted it for good.
    inTrash: server.deleted.filter(({ id }) => inTrash.get(id) === position.id)
      .length,
  })
  const allPositions = () => json({ positions: positions.map(countOf) })

  /** Lets an item change places with the one beside it. */
  const swap = <Item>(items: Item[], item: Item, other?: Item) => {
    if (!other) return false
    const [from, to] = [items.indexOf(item), items.indexOf(other)]
    items[from] = other
    items[to] = item
    return true
  }
  const refused = (code: string, status = 409) => json({ code }, status)

  const answerPositions = (
    [id, action]: string[],
    method: string,
    body: Record<string, unknown>,
  ) => {
    if (!id) {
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

  const change = (banner: Stored, body: Record<string, unknown>) => {
    const at = daysAgo(0)
    const fields = (body.fields as BannerFields | undefined) ?? banner.fields
    const name = String(body.name ?? banner.name).trim()
    if (source(fields) !== source(banner.fields)) {
      banner.sourceRevision += 1
      banner.textChangedAt = at
    }
    if (
      name !== banner.name ||
      JSON.stringify(fields) !== JSON.stringify(banner.fields)
    ) {
      banner.contentEdit = next(banner.contentEdit, at)
    }
    const starts = body.startsOn as string | undefined
    const ends = body.endsOn as string | undefined
    const positionId = String(body.positionId ?? banner.positionId)
    if (starts !== undefined || ends !== undefined || body.positionId) {
      banner.optionsEdit = next(banner.optionsEdit, at)
    }
    if (positionId !== banner.positionId) {
      banners = [banner, ...banners.filter((other) => other !== banner)]
    }
    Object.assign(banner, {
      endsOn: ends === undefined ? banner.endsOn : ends || null,
      fields,
      name,
      positionId,
      startsOn: starts === undefined ? banner.startsOn : starts || day(0),
      updatedAt: at,
      updatedBy: DEMO_USER,
    })
  }

  return {
    answer: ({ body, method, path, url }) => {
      if (!/^\/api\/banners(\/|$)/.test(path)) return
      const [id, action, locale] = path.split('/').slice(3)
      if (id === 'positions') {
        return answerPositions(path.split('/').slice(4), method, body)
      }
      if (!id && method === 'GET') {
        const wanted = url.searchParams.get('showing')
        const found = banners.filter(
          (banner) =>
            banner.positionId === url.searchParams.get('position') &&
            (!wanted || showingOf(banner) === wanted),
        )
        const { items, page, pageSize } = pageOf(found, url, 20)
        return json({
          banners: items.map(answerOf),
          page,
          pageSize,
          total: found.length,
        })
      }
      if (!id) {
        const banner = make(
          `banner-${server.next()}`,
          String(body.name).trim(),
          String(body.positionId),
          [String(body.startsOn || day(0)), String(body.endsOn || '') || null],
          body.fields as BannerFields,
        )
        banner.updatedAt = daysAgo(0)
        banners.unshift(banner)
        return json(answerOf(banner))
      }
      const banner = banners.find((one) => one.id === id)
      if (!banner) {
        const gone = server.deleted.find((item) => item.id === id)
        if (!gone) return refused('NOT_FOUND', 404)
        const { deletedAt, deletedBy } = gone
        const restorable = server.keepsDeleted()
        return json({ code: 'DELETED', deletedAt, deletedBy, restorable }, 410)
      }
      if (action === 'translations') {
        if (method === 'PUT') {
          banner.translations[locale] = {
            complete: body.complete === true,
            fields: body.fields as BannerFields,
            revision: (banner.translations[locale]?.revision ?? 0) + 1,
            sourceRevision: Math.min(
              Number(body.sourceRevision ?? banner.sourceRevision),
              banner.sourceRevision,
            ),
            updatedAt: daysAgo(0),
            updatedBy: DEMO_USER,
          }
        }
        return json(translationOf(banner, locale))
      }
      if (action === 'move') {
        const beside = banners.filter(
          ({ positionId }) => positionId === banner.positionId,
        )
        const other = beside[beside.indexOf(banner) + (body.up ? -1 : 1)]
        return json({ moved: swap(banners, banner, other) })
      }
      if (action === 'stop') {
        if (showingOf(banner) !== 'shown') return refused('NOT_SHOWN')
        banner.stopped = { at: daysAgo(0), by: DEMO_USER, restored: false }
      } else if (action === 'show') {
        if (banner.endsOn && banner.endsOn < day(0)) {
          return refused('PERIOD_OVER')
        }
        banner.stopped = null
      } else if (method === 'PUT') change(banner, body)
      else if (method === 'DELETE') {
        banners = banners.filter((other) => other !== banner)
        server.deleted.unshift(discard(banner, daysAgo(0), DEMO_USER))
        return json({ deletedId: id })
      }
      return json(answerOf(banner))
    },
    changeDefaultLanguage: (from, to) => {
      for (const banner of banners) {
        const { [to]: written, ...others } = banner.translations
        if (!written) continue
        banner.translations = {
          ...others,
          [from]: {
            ...written,
            complete: isWritten(banner.fields),
            fields: banner.fields,
            sourceRevision: banner.sourceRevision,
          },
        }
        banner.fields = written.fields
      }
    },
    documents: () =>
      banners.map((banner) => ({
        collection: 'banners',
        id: banner.id,
        label: { en: 'Banners', ko: '배너' },
        languages: answerOf(banner).languages,
        source: JSON.stringify([banner.fields, banner.translations]),
        status: banner.stopped ? 'draft' : 'published',
        texts: languages().flatMap((locale, index) => {
          const fields = index
            ? banner.translations[locale]?.fields
            : banner.fields
          return fields
            ? [
                {
                  locale,
                  text: `${fields.alt} ${fields.link}`.trim(),
                  title: banner.name,
                },
              ]
            : []
        }),
        title: banner.name,
        updatedAt: banner.updatedAt,
      })),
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
    trashKinds: [
      {
        name: KIND,
        restoredNote: {
          en: 'Restored the banner {name}. It is not on the site until someone shows it again.',
          ko: '{name} 배너를 복원했습니다. 노출은 끝난 상태라 [다시 노출]을 눌러야 사이트에 보입니다.',
        },
        severalNote: {
          en: 'Banners are not on the site until someone shows them again.',
          ko: '배너는 노출이 끝난 상태로 돌아왔습니다. [다시 노출]을 눌러야 사이트에 보입니다.',
        },
        title: { en: 'Banners', ko: LANGUAGE.ko },
      },
    ],
  }
}
