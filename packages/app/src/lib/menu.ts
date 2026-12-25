import type { QueryKey, UseQueryOptions } from '@tanstack/react-query'

import { parts as homes } from '@/plugin-parts/home'

import type { Locale } from './locale'

export type MenuGroup =
  | 'boards'
  | 'commerce'
  | 'content'
  | 'engagement'
  | 'members'
  | 'security'
  | 'site'
  | 'system'

/** One entry of the generated menus.json. */
export interface MenuEntry {
  /** Goes for the pages below it too. */
  adminOnly?: boolean
  children?: MenuEntry[]
  group?: MenuGroup
  /** Name of a Phosphor icon, for an entry without a group. */
  icon?: string
  id: string
  label: string
  labelKo?: string
  order: number
  path: string
  /** Name of the plugin it comes from. Left out below the first level. */
  plugin?: string
}

export type MenuLabel = Record<Locale, string>

export type MenuIconName = MenuGroup | 'home' | 'other' | 'plugins'

export interface MenuLink {
  /** Hidden from standard users like a whole section that is. */
  adminOnly?: boolean
  label: MenuLabel
  path: string
  plugin?: string
  /** A line sets it apart from the links above. */
  separated?: boolean
}

export interface MenuSection {
  /** Hidden from standard users, who cannot use the pages behind it. */
  adminOnly?: boolean
  /** One of the menu itself, or the name of a Phosphor icon from a plugin. */
  icon: MenuIconName | (string & {})
  id: string
  label: MenuLabel
  links: MenuLink[]
  /** A section with a single destination is a link rather than a group. */
  single?: boolean
}

export interface Menu {
  main: MenuSection[]
  /** Always visible at the bottom of the sidebar. */
  pinned: MenuSection[]
  /** Listed after a divider and scrolls with the main sections. */
  settings: MenuSection[]
}

const GROUPS: Record<MenuGroup, MenuLabel> = {
  boards: { en: 'Boards', ko: '게시판' },
  commerce: { en: 'Commerce', ko: '커머스' },
  content: { en: 'Content', ko: '콘텐츠' },
  engagement: { en: 'Engagement', ko: '소통' },
  members: { en: 'Members', ko: '회원' },
  security: { en: 'Admin & Security', ko: '관리자·보안' },
  site: { en: 'Site', ko: '사이트 설정' },
  system: { en: 'System', ko: '시스템' },
}

/** The first page, if a plugin of the build brings one. */
const HOME = Object.entries(homes)
  .slice(0, 1)
  .map(([plugin, { title }]): MenuSection => ({
    icon: 'home',
    id: 'home',
    label: title,
    links: [{ label: title, path: '/', plugin }],
    single: true,
  }))

const PLUGINS: MenuSection = {
  adminOnly: true,
  icon: 'plugins',
  id: 'plugins',
  label: { en: 'Plugins', ko: '플러그인' },
  links: [
    { label: { en: 'Plugins', ko: '플러그인' }, path: '/settings/plugins' },
  ],
  single: true,
}

const labelOf = (entry: MenuEntry): MenuLabel => ({
  en: entry.label,
  ko: entry.labelKo ?? entry.label,
})

const linksOf = (
  entry: MenuEntry,
  plugin = entry.plugin,
  adminOnly = entry.adminOnly,
): MenuLink[] => [
  { adminOnly, label: labelOf(entry), path: entry.path, plugin },
  ...(entry.children ?? []).flatMap((child) =>
    linksOf(child, plugin, adminOnly || child.adminOnly),
  ),
]

/** Arrange what the installed plugins contribute into the fixed admin menu. */
export function buildMenu(menus: MenuEntry[]): Menu {
  const entries = [...menus].sort(
    (a, b) => a.order - b.order || a.path.localeCompare(b.path),
  )
  const group = (id: MenuGroup, adminOnly = false): MenuSection[] => {
    const links = entries
      .filter((entry) => entry.group === id)
      .flatMap((entry) => linksOf(entry))
    return links.length
      ? [{ adminOnly, icon: id, id, label: GROUPS[id], links }]
      : []
  }

  const ungrouped = entries
    .filter((entry) => !entry.group)
    .map((entry): MenuSection => {
      const links = linksOf(entry)
      return {
        icon: entry.icon ?? 'other',
        id: entry.path,
        label: labelOf(entry),
        links,
        single: links.length === 1,
      }
    })

  return {
    main: [
      ...HOME,
      ...group('boards'),
      ...group('content'),
      ...group('members'),
      ...group('engagement'),
      ...group('commerce'),
      ...ungrouped,
    ],
    pinned: [...group('system', true), PLUGINS],
    settings: [...group('site', true), ...group('security', true)],
  }
}

/** Settings of a plugin open from the list of plugins. */
const PLUGIN_SETTINGS = /^\/[^/]+\/settings$/

/** Links of a plugin as its answer tells them, such as one for every board. */
export type LiveLinks = UseQueryOptions<unknown, Error, MenuLink[]>

/** The menu asks, and only looks at the links that `select` makes of the answer. */
export const liveLinks = <Answer, Key extends QueryKey>(
  options: UseQueryOptions<Answer, Error, MenuLink[], Key>,
) => options as unknown as LiveLinks

/** The menu with links in place of the first page of a plugin. */
export function withLinks(menu: Menu, plugin: string, links: MenuLink[]): Menu {
  const put = (sections: MenuSection[]) =>
    sections.flatMap((section) => {
      const place = section.links.findIndex(
        (link) => link.plugin === plugin && link.path === `/${plugin}`,
      )
      if (place < 0) return [section]
      const { adminOnly } = section.links[place]
      const own = links.map((link) => ({ adminOnly, ...link, plugin }))
      const all = section.links.toSpliced(place, 1, ...own)
      return all.length > 0 ? [{ ...section, links: all }] : []
    })
  return {
    main: put(menu.main),
    pinned: put(menu.pinned),
    settings: put(menu.settings),
  }
}

/**
 * The deepest menu link that contains the current page, or the one that the page
 * has named itself.
 */
export function activePath(
  menu: Menu,
  pathname: string,
  place?: string,
): string | undefined {
  const links = [...menu.main, ...menu.settings, ...menu.pinned].flatMap(
    (section) => section.links,
  )
  const paths = links.map(({ path }) => path)
  if (place && paths.includes(place)) return place
  if (PLUGIN_SETTINGS.test(pathname) && !paths.includes(pathname)) {
    return '/settings/plugins'
  }
  const [deepest] = paths
    .filter(
      (path) =>
        pathname === path || (path !== '/' && pathname.startsWith(`${path}/`)),
    )
    .sort((a, b) => b.length - a.length)
  // Pages without a link of their own belong to the first page of their plugin.
  return (
    deepest ??
    links.find(
      ({ path, plugin }) => path === '/' && pathname.startsWith(`/${plugin}/`),
    )?.path
  )
}

/** Whether only an administrator may open the page. The server decides on data. */
export function isAdminOnly(menu: Menu, pathname: string): boolean {
  // Settings pages of plugins are not in the menu.
  if (/^\/settings(\/|$)|\/settings$/.test(pathname)) return true

  const active = activePath(menu, pathname)
  return [...menu.main, ...menu.settings, ...menu.pinned].some((section) =>
    section.links.some(
      (link) => link.path === active && (section.adminOnly || link.adminOnly),
    ),
  )
}

/** What a plugin adds to the menu, whether it shows there or not. */
export const linksBy = (menu: Menu, plugin: string): MenuLink[] =>
  [...menu.main, ...menu.settings, ...menu.pinned]
    .flatMap(({ links }) => links)
    .filter((link) => link.plugin === plugin)

/** The menu without the plugins that someone has hidden. */
export function withoutPlugins(menu: Menu, hidden: string[]): Menu {
  if (hidden.length === 0) return menu
  const rest = (sections: MenuSection[]) =>
    sections.flatMap((section) => {
      const links = section.links.filter(
        ({ plugin }) => !plugin || !hidden.includes(plugin),
      )
      return links.length > 0 ? [{ ...section, links }] : []
    })
  return {
    main: rest(menu.main),
    pinned: rest(menu.pinned),
    settings: rest(menu.settings),
  }
}

export function visibleTo(menu: Menu, isAdmin: boolean): Menu {
  if (isAdmin) return menu
  const visible = (sections: MenuSection[]) =>
    sections.flatMap((section) => {
      const links = section.links.filter(({ adminOnly }) => !adminOnly)
      return section.adminOnly || !links.length ? [] : [{ ...section, links }]
    })
  return {
    main: visible(menu.main),
    pinned: visible(menu.pinned),
    settings: visible(menu.settings),
  }
}
