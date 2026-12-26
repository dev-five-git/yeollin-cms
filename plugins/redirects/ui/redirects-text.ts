import type { Locale } from '@/lib/locale'

import type { RedirectError } from './api'

const TEXT = {
  en: {
    actions: 'Actions',
    add: 'Add redirect',
    added: 'The redirect was added.',
    cancel: 'Cancel',
    columns: { from: 'Old address', to: 'New address', use: 'Use' },
    delete: 'Delete',
    deleteEffect:
      'Visits to the old address will no longer be sent to the new one.',
    deleteFailed: 'Could not delete the redirect. Try again.',
    deleteTitle: 'Delete the redirect?',
    deleted: 'The redirect was deleted.',
    dialog: {
      add: 'Add',
      edit: 'Edit redirect',
      save: 'Save',
      use: 'Use right away',
    },
    another: 'Enter another new address.',
    edit: 'Edit',
    empty: 'There are no redirects yet',
    gone: 'Another administrator has already deleted this redirect.',
    menuOf: (address: string) => `Actions for ${address}`,
    note: 'This only applies to visits to the address of the Yeollin CMS server.',
    noteOnPages:
      'The old addresses of pages on the site are part of editing a page.',
    notOn: 'Could not turn it on.',
    off: 'Off',
    on: 'On',
    refusals: {
      DESTINATION_INVALID:
        'Enter an address that starts with /, or an https address.',
      REDIRECT_LOOP: 'The new address leads back to this old address.',
      SAME_ADDRESS: 'The old and the new address are the same.',
      SOURCE_ADMIN_PAGE: 'Addresses of the admin cannot be used.',
      SOURCE_HOME: 'The first page (/) cannot be used.',
      SOURCE_INVALID:
        'Enter an address that starts with /. It cannot have ? or #.',
      SOURCE_RESERVED:
        'Addresses that the server uses, such as /api, cannot be used.',
    },
    saveFailed: 'Could not save. Try again.',
    saved: 'Saved.',
    search: 'Search by address',
    sourceMissing: 'Enter the old address.',
    taken: (address: string) =>
      `There already is a redirect for this old address: ${address}`,
    title: 'Redirects',
    total: (count: number) => `${count.toLocaleString()} total`,
    undone: 'This cannot be undone.',
    useOf: (address: string) => `Use ${address}`,
  },
  ko: {
    actions: '작업',
    add: '리다이렉트 추가',
    added: '리다이렉트를 추가했습니다.',
    cancel: '취소',
    columns: { from: '옛 주소', to: '새 주소', use: '사용' },
    delete: '삭제',
    deleteEffect: '옛 주소로 들어온 방문을 더 이상 새 주소로 보내지 않습니다.',
    deleteFailed: '리다이렉트를 삭제하지 못했습니다. 다시 시도해 주세요.',
    deleteTitle: '리다이렉트를 삭제할까요?',
    deleted: '리다이렉트를 삭제했습니다.',
    dialog: {
      add: '추가',
      edit: '리다이렉트 수정',
      save: '저장',
      use: '바로 사용',
    },
    another: '다른 새 주소를 입력하세요.',
    edit: '수정',
    empty: '아직 만든 리다이렉트가 없습니다',
    gone: '다른 관리자가 먼저 삭제한 리다이렉트입니다.',
    menuOf: (address: string) => `${address} 작업`,
    note: '열린 CMS 서버 주소로 들어온 방문에만 적용됩니다.',
    noteOnPages:
      '사이트에 보이는 페이지의 옛 주소는 페이지 편집에서 관리합니다.',
    notOn: '켜지 못했습니다.',
    off: '사용 안 함',
    on: '사용',
    refusals: {
      DESTINATION_INVALID: '/로 시작하는 주소나 https 주소를 입력하세요.',
      REDIRECT_LOOP: '새 주소로 보내면 이 옛 주소로 다시 돌아옵니다.',
      SAME_ADDRESS: '옛 주소와 새 주소가 같습니다.',
      SOURCE_ADMIN_PAGE: '관리자 화면 주소는 쓸 수 없습니다.',
      SOURCE_HOME: '첫 화면(/)은 쓸 수 없습니다.',
      SOURCE_INVALID: '/로 시작하는 주소를 입력하세요. ?와 #은 쓸 수 없습니다.',
      SOURCE_RESERVED: '/api처럼 서버가 쓰는 주소는 쓸 수 없습니다.',
    },
    saveFailed: '저장하지 못했습니다. 다시 시도해 주세요.',
    saved: '저장했습니다.',
    search: '주소로 검색',
    sourceMissing: '옛 주소를 입력하세요.',
    taken: (address: string) => `이미 있는 옛 주소입니다: ${address}`,
    title: '리다이렉트',
    total: (count: number) => `총 ${count.toLocaleString()}개`,
    undone: '삭제하면 되돌릴 수 없습니다.',
    useOf: (address: string) => `${address} 사용`,
  },
}

export type RedirectsText = (typeof TEXT)['ko']

export const redirectsText = (locale: Locale): RedirectsText => TEXT[locale]

/** Why the server refuses a redirect, if it is about one of the addresses. */
export const refusalOf = (
  { code, usedBy }: Pick<RedirectError, 'code' | 'usedBy'>,
  text: RedirectsText,
) => {
  if (code === 'SOURCE_TAKEN') return text.taken(usedBy)
  return code in text.refusals
    ? text.refusals[code as keyof RedirectsText['refusals']]
    : undefined
}
