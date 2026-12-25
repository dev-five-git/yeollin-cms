import type { Locale } from '@/lib/locale'
import { listed, listedInEnglish } from '@/lib/particles'

import type { EraseReason, PastDisposal, RetentionPeriod } from './api'

const english = (count: number, one: string) =>
  `${count.toLocaleString()} ${one}${count === 1 ? '' : 's'}`

const TEXT = {
  en: {
    actions: 'Actions',
    cancel: 'Cancel',
    empty: {
      history: 'Nothing was deleted yet',
      upcoming: 'No data is due to be deleted',
    },
    erase: {
      confirm: 'Delete',
      confirming: 'Deleting',
      detail: 'Reason in detail',
      detailExample: 'Write the reason in detail',
      detailMissing: 'Enter the reason in detail.',
      detailNote: 'Leave out names and contacts.',
      done: 'Deleted the data.',
      failed: 'Could not delete the data. Try again.',
      final: 'This cannot be undone',
      label: 'Delete now',
      labelOf: (name: string) => `Delete now: ${name}`,
      reason: 'Reason',
      reasonHelp: 'It stays in the history.',
      reasonMissing: 'Choose a reason.',
      title: 'Delete it now?',
      unchosen: 'Choose a reason',
    },
    history: {
      actor: 'Done by',
      byAdministrator: 'By an administrator',
      byItself: 'Automatic',
      deletedAccount: 'Deleted account',
      how: 'How',
      items: 'Items',
      itemsOf: (count: number) => english(count, 'item'),
      system: 'System',
      time: 'Deleted at',
    },
    kind: 'Type',
    menu: 'More',
    missing: {
      text: 'The data stays until someone deletes it. Choose the period that your privacy policy says in [Retention periods].',
      title: (titles: string[]) =>
        `No period was chosen for: ${listedInEnglish(titles)}`,
    },
    months: (months: number) =>
      months % 12 ? english(months, 'month') : english(months / 12, 'year'),
    name: 'Data',
    never: 'Never deleted automatically',
    on: 'Deletion day',
    over: (after: string) => `Period ${after} is over`,
    periods: {
      checking: 'Checking',
      failed: 'Could not save. Try again.',
      first: {
        overdue: (title: string, count: number) =>
          `The period of ${count.toLocaleString()} of them (${title}) is over already. They are deleted at the next 3 a.m., which cannot be undone.`,
        stays:
          'A day that is set stays, also if you choose another period later.',
        title: (title: string) => `This is for existing data, too: ${title}`,
      },
      label: 'Retention periods',
      note: 'Choose the periods that your privacy policy says. Look at what the law requires, too.',
      off: (title: string, count: number) =>
        `${count.toLocaleString()} are still deleted on their day: ${title}`,
      planned: {
        text: 'Another period is only for days that are set after you save.',
        title: (count: number) =>
          count === 1
            ? 'The deletion that is due stays as it is'
            : `The ${count.toLocaleString()} deletions that are due stay as they are`,
      },
      save: 'Save',
      saved: 'Saved.',
      saving: 'Saving',
    },
    reason: 'Reason',
    reasons: {
      expired: 'Period is over',
      left: 'Left the site',
      other: 'Other',
      request: 'Request of the person',
      unneeded: 'No longer needed',
    } satisfies Record<PastDisposal['reason'], string>,
    tabs: { history: 'History', upcoming: 'Due' },
    title: 'Data disposal',
    within: (period: string, after: string) => `${period} ${after}`,
  },
  ko: {
    actions: '할 일',
    cancel: '취소',
    empty: {
      history: '아직 파기한 정보가 없습니다',
      upcoming: '파기할 예정인 정보가 없습니다',
    },
    erase: {
      confirm: '파기',
      confirming: '파기하는 중',
      detail: '자세한 사유',
      detailExample: '자세한 사유를 적어 주세요',
      detailMissing: '자세한 사유를 입력하세요.',
      detailNote: '이름이나 연락처는 적지 마세요.',
      done: '파기했습니다.',
      failed: '파기하지 못했습니다. 다시 시도해 주세요.',
      final: '되돌릴 수 없습니다',
      label: '지금 파기',
      labelOf: (name: string) => `${name} 지금 파기`,
      reason: '사유',
      reasonHelp: '파기 내역에 남습니다.',
      reasonMissing: '사유를 고르세요.',
      title: '지금 파기할까요?',
      unchosen: '사유를 고르세요',
    },
    history: {
      actor: '처리자',
      byAdministrator: '관리자 파기',
      byItself: '자동 파기',
      deletedAccount: '지운 계정',
      how: '처리 방식',
      items: '건수',
      itemsOf: (count: number) => `${count.toLocaleString()}건`,
      system: '시스템',
      time: '파기 일시',
    },
    kind: '종류',
    menu: '더 보기',
    missing: {
      text: '정하지 않으면 계속 남습니다. [보관 기간 설정]에서 개인정보처리방침에 적은 기간과 같게 정하세요.',
      title: (titles: string[]) =>
        `${listed(titles)}의 보관 기간을 정하지 않았습니다`,
    },
    months: (months: number) =>
      months % 12 ? `${months}개월` : `${months / 12}년`,
    name: '대상',
    never: '자동으로 파기하지 않음',
    on: '파기 예정일',
    over: (after: string) => `${after} 보관 기간 끝`,
    periods: {
      checking: '확인하는 중',
      failed: '저장하지 못했습니다. 다시 시도해 주세요.',
      first: {
        overdue: (title: string, count: number) =>
          `기간이 벌써 지난 ${title} ${count.toLocaleString()}건은 다음 새벽 3시에 파기하고, 되돌릴 수 없습니다.`,
        stays: '정해진 예정일은 나중에 기간을 바꿔도 그대로입니다.',
        title: (title: string) => `이미 있는 ${title}에도 적용합니다`,
      },
      label: '보관 기간 설정',
      note: '개인정보처리방침에 적은 기간과 같게 정하세요. 법령에서 정한 기간도 확인하세요.',
      off: (title: string, count: number) =>
        `이미 예정된 ${title} ${count.toLocaleString()}건은 예정일에 파기합니다`,
      planned: {
        text: '바꾼 기간은 저장한 뒤 새로 잡히는 파기 예정부터 적용됩니다.',
        title: (count: number) =>
          `이미 잡힌 파기 예정 ${count.toLocaleString()}건은 바뀌지 않습니다`,
      },
      save: '저장',
      saved: '저장했습니다.',
      saving: '저장하는 중',
    },
    reason: '사유',
    reasons: {
      expired: '보관 기간 끝',
      left: '탈퇴',
      other: '기타',
      request: '본인 요청',
      unneeded: '보관할 까닭이 없어짐',
    } satisfies Record<'expired' | 'left' | EraseReason, string>,
    tabs: { history: '파기 내역', upcoming: '파기 예정' },
    title: '개인정보 파기',
    within: (period: string, after: string) => `${after} ${period}`,
  },
}

export const disposalText = (locale: Locale) => TEXT[locale]
export type DisposalText = ReturnType<typeof disposalText>

/** What to call a period in a list of choices. */
export const periodName = (
  { atOnce }: RetentionPeriod,
  months: number | null,
  locale: Locale,
) => {
  const text = disposalText(locale)
  if (months) return text.months(months)
  return atOnce?.[locale] ?? text.never
}
