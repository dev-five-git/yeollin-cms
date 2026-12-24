import { useKeepsDeleted } from '@/components/layout/build-context'
import type { Locale } from '@/lib/locale'
import { useCurrentUser } from '@/lib/session'

/** Only the first of the two may open the trash. */
const TEXT = {
  en: {
    admin: {
      edited: 'Restore it from the trash to save it again.',
      restorable: 'It can be restored from the trash for 30 days.',
    },
    gone: 'This cannot be undone.',
    user: {
      edited:
        'Ask an administrator to restore it if you want to save it again.',
      restorable: 'An administrator can restore it from the trash for 30 days.',
    },
  },
  ko: {
    admin: {
      edited: '휴지통에서 복원하면 다시 저장할 수 있습니다.',
      restorable: '휴지통에서 30일 동안 복원할 수 있습니다.',
    },
    gone: '삭제하면 되돌릴 수 없습니다.',
    user: {
      edited: '다시 저장하려면 최고 관리자에게 복원을 요청하세요.',
      restorable: '30일 안에는 최고 관리자가 휴지통에서 복원할 수 있습니다.',
    },
  },
}

/** What deleting means in this build, for the person who is signed in. */
export function useRestoreNote(locale: Locale) {
  const kept = useKeepsDeleted()
  const { gone, ...roles } = TEXT[locale]
  const note = roles[useCurrentUser()?.role === 'admin' ? 'admin' : 'user']
  return {
    /** How to go on with something that was deleted meanwhile. */
    edited: note.edited,
    kept,
    /** Before something is deleted. */
    warning: kept ? note.restorable : gone,
  }
}
