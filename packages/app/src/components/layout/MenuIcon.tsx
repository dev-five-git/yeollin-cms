import { ChatTextIcon } from '@phosphor-icons/react/dist/ssr/ChatText'
import { FileTextIcon } from '@phosphor-icons/react/dist/ssr/FileText'
import { GearSixIcon } from '@phosphor-icons/react/dist/ssr/GearSix'
import { GlobeIcon } from '@phosphor-icons/react/dist/ssr/Globe'
import { HouseIcon } from '@phosphor-icons/react/dist/ssr/House'
import { NewspaperIcon } from '@phosphor-icons/react/dist/ssr/Newspaper'
import { PuzzlePieceIcon } from '@phosphor-icons/react/dist/ssr/PuzzlePiece'
import { ShieldCheckIcon } from '@phosphor-icons/react/dist/ssr/ShieldCheck'
import { SquaresFourIcon } from '@phosphor-icons/react/dist/ssr/SquaresFour'
import { StorefrontIcon } from '@phosphor-icons/react/dist/ssr/Storefront'
import { UsersIcon } from '@phosphor-icons/react/dist/ssr/Users'

import type { MenuIconName } from '@/lib/menu'

const ICONS = {
  boards: NewspaperIcon,
  commerce: StorefrontIcon,
  content: FileTextIcon,
  dashboard: HouseIcon,
  engagement: ChatTextIcon,
  members: UsersIcon,
  other: SquaresFourIcon,
  plugins: PuzzlePieceIcon,
  security: ShieldCheckIcon,
  site: GlobeIcon,
  system: GearSixIcon,
}

export function MenuIcon({ name }: { name: MenuIconName }) {
  const Icon = ICONS[name]
  return <Icon aria-hidden="true" size={20} />
}
