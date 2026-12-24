import type { Locale } from '@/lib/locale'
import { useCurrentUser } from '@/lib/session'

/** Only the first of the two may open the trash. */
const TEXT = {
  en: {
    admin: {
      edited: 'Restore it from the trash to save it again.',
      restorable: 'It can be restored from the trash for 30 days.',
    },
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
    user: {
      edited: '다시 저장하려면 최고 관리자에게 복원을 요청하세요.',
      restorable: '30일 안에는 최고 관리자가 휴지통에서 복원할 수 있습니다.',
    },
  },
}

/** How something can come back, for the person who is signed in. */
export function useRestoreNote(locale: Locale) {
  return TEXT[locale][useCurrentUser()?.role === 'admin' ? 'admin' : 'user']
}
