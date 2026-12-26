import type { DemoDisposalKind } from '@/lib/demo'

import type { DemoInquiry } from './demo-inquiries'

/**
 * Inquiries go once their period is over, as `plugins/inquiries/src/keeping.rs` has it. All of
 * them keep the one that they came in with.
 */
export const demoDisposal = (
  inquiries: () => DemoInquiry[],
  erase: (id: string) => void,
  maskedName: (name: string) => string,
): DemoDisposalKind => ({
  after: { en: 'after they are done', ko: '처리 후' },
  atOnce: null,
  endless: {
    en: 'Only inquiries that come in after you save stay until someone deletes them.',
    ko: '저장한 뒤 접수하는 문의만 자동으로 파기하지 않습니다.',
  },
  erase: (id) => {
    // Someone may have opened it again.
    if (!inquiries().some((own) => own.id === id && own.eraseOn)) return 0
    erase(id)
    return 1
  },
  foresee: () => ({ overdue: 0, planned: inquiries().length }),
  from: { en: 'From the day they are done', ko: '처리를 마친 날부터' },
  intake: {
    changed: {
      en: 'The inquiries that are there keep their period',
      ko: '이미 접수한 문의의 기간은 바뀌지 않습니다',
    },
    changedNote: {
      en: 'Another period is only for inquiries that come in after you save. Check the period in the consent of the inquiry settings, too.',
      ko: '바꾼 기간은 저장한 뒤 접수하는 문의부터 적용됩니다. 문의 설정의 동의 문구에 적힌 기간도 확인하세요.',
    },
    first: {
      en: 'Also applies to inquiries that came in without a period',
      ko: '기간 없이 접수한 문의에도 적용합니다',
    },
    firstNote: {
      en: 'They keep this period even if you choose another one later.',
      ko: '이 기간은 나중에 바꿔도 이미 접수한 문의에는 그대로 적용됩니다.',
    },
    firstOverdue: {
      en: 'The period of {count} of them is over already. They are deleted at the next 3 a.m., which cannot be undone.',
      ko: '기간이 벌써 지난 문의 {count}건은 다음 새벽 3시에 파기하고, 되돌릴 수 없습니다.',
    },
    off: {
      en: 'Inquiries that are still deleted after the period they came in with: {count}',
      ko: '이미 접수한 문의 {count}건은 접수할 때의 기간대로 파기합니다',
    },
  },
  list: () =>
    inquiries().flatMap(({ eraseOn, id, name, number }) => {
      if (!eraseOn) return []
      const who = maskedName(name)
      const title = `${who} (#${number})`
      return {
        id,
        items: 1,
        name: { en: title, ko: title },
        on: eraseOn,
        until: null,
        warning: {
          en: `This deletes the inquiry of ${title} with its files, answers, and notes before the day (${eraseOn}). The history does not keep who asked or what.`,
          ko: `${who} 님의 문의(#${number})를 첨부 파일, 답변, 메모와 함께 예정일(${eraseOn})보다 먼저 파기합니다. 파기 내역에는 이름과 문의 내용을 남기지 않습니다.`,
        },
      }
    }),
  months: 36,
  name: 'inquiries',
  // None of them came in without a period.
  schedule: () => undefined,
  title: { en: 'Inquiries', ko: '1:1 문의' },
})
