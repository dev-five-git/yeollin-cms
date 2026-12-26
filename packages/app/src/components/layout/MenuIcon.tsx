import type { Icon } from '@phosphor-icons/react'
import { ChatCircleTextIcon } from '@phosphor-icons/react/dist/ssr/ChatCircleText'
import { FileTextIcon } from '@phosphor-icons/react/dist/ssr/FileText'
import { GearSixIcon } from '@phosphor-icons/react/dist/ssr/GearSix'
import { GlobeSimpleIcon } from '@phosphor-icons/react/dist/ssr/GlobeSimple'
import { HouseIcon } from '@phosphor-icons/react/dist/ssr/House'
import { NewspaperIcon } from '@phosphor-icons/react/dist/ssr/Newspaper'
import { PuzzlePieceIcon } from '@phosphor-icons/react/dist/ssr/PuzzlePiece'
import { ShieldCheckIcon } from '@phosphor-icons/react/dist/ssr/ShieldCheck'
import { SquaresFourIcon } from '@phosphor-icons/react/dist/ssr/SquaresFour'
import { StorefrontIcon } from '@phosphor-icons/react/dist/ssr/Storefront'
import { UsersIcon } from '@phosphor-icons/react/dist/ssr/Users'

import type { MenuIconName, MenuSection } from '@/lib/menu'
import { icons } from '@/plugin-parts/icons'

const ICONS: Record<MenuIconName, Icon> = {
  boards: NewspaperIcon,
  commerce: StorefrontIcon,
  content: FileTextIcon,
  engagement: ChatCircleTextIcon,
  home: HouseIcon,
  members: UsersIcon,
  other: SquaresFourIcon,
  plugins: PuzzlePieceIcon,
  security: ShieldCheckIcon,
  site: GlobeSimpleIcon,
  system: GearSixIcon,
}

export function MenuIcon({ name }: { name: MenuSection['icon'] }) {
  const known: Record<string, Icon | undefined> = { ...icons, ...ICONS }
  const Icon = known[name] ?? ICONS.other
  return <Icon aria-hidden="true" size={20} />
}
