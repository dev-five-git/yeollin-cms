'use client'

import { Text, VStack } from '@devup-ui/react'
import { useEffect, useState } from 'react'

import { Alert } from '@/components/common/Alert'
import { Button } from '@/components/common/Button'
import { LabeledCheckbox } from '@/components/common/LabeledCheckbox'
import { Modal, ModalActions, ModalBody } from '@/components/common/Modal'
import { ContentRequestError } from '@/lib/content'
import { useLocale } from '@/lib/locale'
import { watchRestore } from '@/lib/restore'
import { showToast } from '@/lib/toast'

import { type Backup, check, request, type RestoreOutlook } from './api'
import type { BackupText } from './backup-text'
import { CloseButton, NoRoomNote } from './NoRoomDialog'
import { sizeOf } from './size'

/** Tells what a restore means, after the server has looked whether it is possible. Figma:
 * 10:38236, 339:190466, 340:191006, 340:191195, 340:197077, 340:197327, 344:202164, and
 * 344:204461. */
export function RestoreDialog({
  backup: { id, madeAt, size },
  isApart,
  onBegun,
  onClose,
  text,
  time,
}: {
  backup: Backup
  /** Whether the backups are on another disk. */
  isApart: boolean
  onBegun: () => void
  onClose: () => void
  text: BackupText
  time: (moment: string) => string
}) {
  const words = text.restore
  const [outlook, setOutlook] = useState<RestoreOutlook>()
  const [failed, setFailed] = useState(false)
  const [agreed, setAgreed] = useState(false)
  const [busy, setBusy] = useState(false)

  useEffect(() => {
    const asking = new AbortController()
    check(id, asking.signal).then(setOutlook, () => {
      if (!asking.signal.aborted) setFailed(true)
    })
    return () => asking.abort()
  }, [id])

  const restore = async () => {
    if (busy) return
    setBusy(true)
    // From now on nothing else works, but this page has to stay.
    watchRestore(true)
    try {
      await request(`/restores/${id}`, 'POST')
      onBegun()
    } catch (cause) {
      watchRestore(false)
      const isBusy =
        cause instanceof ContentRequestError && cause.body.code === 'BUSY'
      showToast(isBusy ? text.busy : words.failed, 'error')
      setBusy(false)
    }
  }

  const state = outlook?.state
  const isRefused = state && state !== 'ready'
  const title = !isRefused
    ? words.title
    : state === 'noRoom'
      ? words.noRoom
      : state === 'waits'
        ? words.waits.titleOfDialog
        : words.refused
  return (
    <Modal
      describedBy="restore"
      locked={busy}
      onClose={onClose}
      role="alertdialog"
      title={title}
    >
      <ModalBody>
        <VStack aria-live="polite" gap="16px" id="restore">
          <Text color="$text" typography="body" wordBreak="keep-all">
            {words.asBackup(time(madeAt), sizeOf(size))}
          </Text>
          {!outlook && !failed && (
            <Text color="$text" typography="body" wordBreak="keep-all">
              {words.checkingNote}
            </Text>
          )}
          {failed && <Alert title={words.failedCheck} tone="error" />}
          {(state === 'damaged' || state === 'newer') && (
            <Alert
              description={words[state].text}
              title={words[state].title}
              tone="error"
            />
          )}
          {state === 'waits' && (
            <>
              {outlook?.room && (
                <Text color="$text" typography="body" wordBreak="keep-all">
                  {text.room.amounts(outlook.room)}
                </Text>
              )}
              <Alert
                description={words.waits.text(isApart)}
                title={words.waits.title}
                tone="error"
              />
            </>
          )}
          {state === 'noRoom' && outlook?.room && (
            <NoRoomNote room={outlook.room} text={text} />
          )}
          {state === 'ready' && outlook && (
            <Effects outlook={outlook} text={text} />
          )}
        </VStack>
        {state === 'ready' && (
          <LabeledCheckbox
            checked={agreed}
            disabled={busy}
            onChange={() => setAgreed(!agreed)}
          >
            {outlook?.otherKey ? words.checkKey : words.check}
          </LabeledCheckbox>
        )}
      </ModalBody>
      <ModalActions>
        <CloseButton>
          {isRefused || failed ? text.close : text.cancel}
        </CloseButton>
        {!isRefused && !failed && (
          <Button
            aria-busy={busy || !outlook}
            disabled={busy || !agreed}
            onClick={() => void restore()}
            variant="danger"
          >
            {outlook ? words.confirm : words.checking}
          </Button>
        )}
      </ModalActions>
    </Modal>
  )
}

function Effects({
  outlook: {
    advice,
    comesBack,
    goesBack,
    missingPlugins,
    otherKey,
    staysErased,
    withoutKey,
  },
  text: { restore: words },
}: {
  outlook: RestoreOutlook
  text: BackupText
}) {
  const locale = useLocale()
  const paragraphs = [
    words.replaced,
    words.signIn,
    ...goesBack.map((what) => what[locale]),
    staysErased.length > 0 &&
      words.erased(staysErased.map((what) => what[locale])),
  ].filter((paragraph) => paragraph !== false)
  return (
    <>
      {otherKey && (
        <>
          <Alert
            description={words.key.text}
            title={words.key.title}
            tone="warning"
          />
          {withoutKey.length > 0 && (
            <>
              <Text color="$text" typography="body600">
                {words.key.effects}
              </Text>
              <Text
                as="ul"
                color="$text"
                my="0"
                pl="1.5em"
                typography="body"
                wordBreak="keep-all"
              >
                {withoutKey.map((what) => (
                  <li key={what.en}>{what[locale]}</li>
                ))}
              </Text>
            </>
          )}
        </>
      )}
      {comesBack.length > 0 && (
        <Alert
          description={[
            words.another.text(comesBack.map((what) => what[locale])),
            ...advice.map((what) => what[locale]),
          ].join(' ')}
          title={words.another.title}
          tone="warning"
        />
      )}
      {missingPlugins.length > 0 && (
        <Alert
          description={
            missingPlugins.some(({ personalData }) => personalData)
              ? words.missing.personal
              : words.missing.plain
          }
          title={words.missing.title(
            missingPlugins.map(({ title }) => title[locale]),
          )}
          tone="warning"
        />
      )}
      {paragraphs.map((paragraph) => (
        <Text
          key={paragraph}
          color="$text"
          typography="body"
          wordBreak="keep-all"
        >
          {paragraph}
        </Text>
      ))}
      <Alert
        description={words.api.text}
        title={words.api.title}
        tone="warning"
      />
    </>
  )
}
