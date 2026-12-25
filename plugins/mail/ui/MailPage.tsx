'use client'

import { Tab, TabList, TabPanel, TabTrigger } from '@devup-ui/components'
import { Box, css } from '@devup-ui/react'
import { GearSixIcon } from '@phosphor-icons/react/dist/ssr/GearSix'
import type { ReactNode } from 'react'

import { Alert, type AlertProps } from '@/components/common/Alert'
import { Button } from '@/components/common/Button'
import { PageBody } from '@/components/layout/PageBody'
import { useVisit } from '@/lib/leave'
import { useLocale } from '@/lib/locale'

import { HISTORY_PATH, MAIL_PATH, SETTINGS_PATH } from './api'
import { mailsText } from './mails-text'

/** Around what mails say and which were sent. Figma: 10:35761 and 10:36076. */
export function MailPage({
  children,
  notice,
  onBack,
  path,
}: {
  children: ReactNode
  /** Why no mails can be sent. */
  notice?: AlertProps
  /** On mobile the page shows one template, with a way back to the others. */
  onBack?: () => void
  path: typeof HISTORY_PATH | typeof MAIL_PATH
}) {
  const text = mailsText(useLocale())
  const visit = useVisit()
  const rest = [onBack ? 'none' : 'flex', 'flex']

  return (
    <PageBody
      action={
        <Button
          icon={
            <Box color="$caption" display="flex">
              <GearSixIcon aria-hidden="true" size={20} />
            </Box>
          }
          onClick={() => visit(`${SETTINGS_PATH}?from=mail`)}
          variant="secondary"
        >
          {text.settings}
        </Button>
      }
      item={onBack && { onBack }}
      title={text.title}
    >
      <Tab
        className={css({
          display: 'flex',
          flexDirection: 'column',
          gap: ['16px', '24px'],
        })}
        onValueChange={(next) => visit(next)}
        value={path}
      >
        <Box borderBottom="solid 1px $border" display={rest}>
          <TabList
            aria-label={text.title}
            className={css({
              backgroundImage: 'none',
              flex: '1',
              gap: '24px',
              m: '-3px',
              minW: '0',
            })}
            colors={{ primaryText: 'var(--link)', text: 'var(--caption)' }}
          >
            {[
              { label: text.templates, value: MAIL_PATH },
              { label: text.history, value: HISTORY_PATH },
            ].map(({ label, value }) => (
              <TabTrigger
                key={value}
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
                value={value}
              >
                {label}
              </TabTrigger>
            ))}
          </TabList>
        </Box>
        {notice && (
          <Box display={[onBack ? 'none' : 'block', 'block']}>
            <Alert {...notice} />
          </Box>
        )}
        <TabPanel className={css({ p: '0' })} value={path}>
          {children}
        </TabPanel>
      </Tab>
    </PageBody>
  )
}
