'use client'

import { Card } from '@/components/common/Card'
import { FormRow } from '@/components/common/FormRow'
import { InfoTable } from '@/components/common/InfoTable'
import { Switch } from '@/components/common/Switch'
import { useLocale } from '@/lib/locale'

import { pluginText } from './plugin-text'
import type { InMenu } from './use-in-menu'

/** Hides a plugin from the menu. The first card of its settings. Figma: SY-02 (10:40302). */
export function MenuCard({
  inMenu: { change, links, shown = true },
  stays = 'other',
}: {
  inMenu: InMenu
  /** What hiding does not touch. */
  stays?: 'media' | 'other' | 'site'
}) {
  const locale = useLocale()
  const text = pluginText(locale)
  if (links.length === 0) return null
  return (
    <Card title={text.menu}>
      <InfoTable>
        <FormRow
          group="switch"
          help={text.menuHelp(
            links.map(({ label }) => label[locale]),
            text.stays[stays],
          )}
          id="in-menu"
          label={text.menuShown}
          tight
        >
          <Switch checked={shown} label={text.menuShown} onChange={change}>
            {shown ? text.on : text.off}
          </Switch>
        </FormRow>
      </InfoTable>
    </Card>
  )
}
