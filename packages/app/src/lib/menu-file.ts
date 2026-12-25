import { readFile } from 'fs/promises'
import path from 'path'

import { buildMenu, type Menu } from './menu'
import type { ListedPlugin, Plugin } from './plugins'

/** What prebuild wrote from the plugins this build includes. */
const generated = async (name: string) =>
  JSON.parse(await readFile(path.join(process.cwd(), 'src', name), 'utf-8'))

export const readMenu = async (): Promise<Menu> =>
  buildMenu(await generated('menus.json'))

export const readPlugins = (): Promise<ListedPlugin[]> =>
  generated('plugins.json').catch(() => [])

/** The part of it that goes into every page. */
export const readBuild = async (): Promise<Plugin[]> =>
  (await readPlugins()).map(
    ({
      collections = [],
      chooses_periods,
      name,
      own_content = [],
      restores_trash,
      title,
      title_ko,
    }) => ({
      collections: [...collections, ...own_content].map(
        ({ adminOnly, label, labelKo, name, pagePath, searched }) => ({
          adminOnly,
          label,
          labelKo,
          name,
          pagePath,
          searched,
        }),
      ),
      chooses_periods,
      name,
      restores_trash,
      title,
      title_ko,
    }),
  )
