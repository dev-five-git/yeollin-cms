import { readFile } from 'fs/promises'
import path from 'path'

import { buildMenu, type Menu } from './menu'

/** Menu that prebuild wrote from the plugins this build includes. */
export async function readMenu(): Promise<Menu> {
  return buildMenu(
    JSON.parse(
      await readFile(path.join(process.cwd(), 'src', 'menus.json'), 'utf-8'),
    ),
  )
}
