import { TabList, TabTrigger } from '@devup-ui/components'
import { css } from '@devup-ui/react'

/** The tabs of a page, inside of a `Tab`. Whatever is around them draws the line below. */
export function TabRow({
  label,
  tabs,
}: {
  label: string
  tabs: readonly { label: string; value: string }[]
}) {
  return (
    <TabList
      aria-label={label}
      className={css({
        backgroundImage: 'none',
        flex: ['none', '1'],
        gap: '24px',
        m: '-3px',
        minW: '0',
      })}
      colors={{ primaryText: 'var(--link)', text: 'var(--caption)' }}
    >
      {tabs.map((tab) => (
        <TabTrigger
          key={tab.value}
          className={css({
            fontSize: '15px',
            fontWeight: '600',
            h: '46px',
            letterSpacing: 'inherit',
            pb: '2px',
            pt: '0',
            px: '4px',
            typography: 'body600',
            whiteSpace: 'nowrap',
          })}
          value={tab.value}
        >
          {tab.label}
        </TabTrigger>
      ))}
    </TabList>
  )
}
