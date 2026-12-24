import type { Icon } from '@phosphor-icons/react'
import { AtIcon } from '@phosphor-icons/react/dist/ssr/At'
import { CalendarBlankIcon } from '@phosphor-icons/react/dist/ssr/CalendarBlank'
import { CheckSquareIcon } from '@phosphor-icons/react/dist/ssr/CheckSquare'
import { FileIcon } from '@phosphor-icons/react/dist/ssr/File'
import { HashIcon } from '@phosphor-icons/react/dist/ssr/Hash'
import { ParagraphIcon } from '@phosphor-icons/react/dist/ssr/Paragraph'
import { PhoneIcon } from '@phosphor-icons/react/dist/ssr/Phone'
import { RadioButtonIcon } from '@phosphor-icons/react/dist/ssr/RadioButton'
import { ShieldCheckIcon } from '@phosphor-icons/react/dist/ssr/ShieldCheck'
import { TextTIcon } from '@phosphor-icons/react/dist/ssr/TextT'

import type { FieldKind } from '@/lib/forms'

export const KIND_ICONS: Record<FieldKind, Icon> = {
  checkbox: CheckSquareIcon,
  consent: ShieldCheckIcon,
  date: CalendarBlankIcon,
  email: AtIcon,
  file: FileIcon,
  multiselect: CheckSquareIcon,
  number: HashIcon,
  phone: PhoneIcon,
  select: RadioButtonIcon,
  text: TextTIcon,
  textarea: ParagraphIcon,
}
