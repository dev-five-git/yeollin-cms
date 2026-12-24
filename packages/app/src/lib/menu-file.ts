import { readFile } from 'fs/promises'
import path from 'path'

import { buildMenu, type Menu } from './menu'
import type { Plugin } from './plugins'

/** What prebuild wrote from the plugins this build includes. */
const generated = async (name: string) =>
  JSON.parse(await readFile(path.join(process.cwd(), 'src', name), 'utf-8'))

export const readMenu = async (): Promise<Menu> =>
  buildMenu(await generated('menus.json'))

/** Whether one of the plugins brings back what people delete. */
export async function keepsDeleted(): Promise<boolean> {
  const plugins: Plugin[] = await generated('plugins.json').catch(() => [])
  return plugins.some(({ restores_trash }) => restores_trash)
}
