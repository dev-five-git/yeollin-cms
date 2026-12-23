import { useQuery } from '@tanstack/react-query'

import { type ContentConflict, editTime } from '@/lib/content-edit'
import { useLocale } from '@/lib/locale'
import { siteQuery } from '@/lib/site'

const TEXT = {
  en: {
    back: 'Back to my text',
    changed: (who: string, time: string, what: string) =>
      `${who} changed ${what} at ${time}.`,
    compare: (who: string, time: string, what: string) =>
      `Shows only what differs from ${what} that ${who} saved at ${time}. You can copy parts into your text.`,
    compareTitle: 'Compare with the latest version',
    content: (language: string) => `the ${language} content of this page`,
    deleted: (who: string, time: string) =>
      `${who} deleted this page at ${time}, so it cannot be saved. What you wrote is still on the screen. Copy the parts you need.`,
    deletedTitle: 'This page was deleted',
    kept: (who: string) =>
      `What you wrote is still here. "Save anyway" replaces the changes of ${who} with yours.`,
    latest: 'Latest',
    list: 'To the list',
    mine: 'What I wrote',
    same: 'Nothing differs from the latest version.',
    save: 'Save anyway',
    savedContent: (language: string) => `the ${language} content`,
    savedShared: 'the slug and image',
    shared: 'the slug or image of this page',
    show: 'Show latest version',
    title: 'Someone else changed this first',
  },
  ko: {
    back: '내 글로 돌아가기',
    changed: (who: string, time: string, what: string) =>
      `${who} 관리자가 ${time}에 ${what} 고쳤습니다.`,
    compare: (who: string, time: string, what: string) =>
      `${who} 관리자가 ${time}에 저장한 ${what} 다른 칸만 보여 줍니다. 필요한 부분은 복사해서 내 글에 넣을 수 있습니다.`,
    compareTitle: '최신 내용과 비교',
    content: (language: string) => `이 페이지의 ${language} 내용을`,
    deleted: (who: string, time: string) =>
      `${who} 관리자가 ${time}에 이 페이지를 삭제해서 저장할 수 없습니다. 내가 쓴 내용은 아직 화면에 있으니 필요한 부분을 복사해 두세요.`,
    deletedTitle: '이 페이지가 삭제되었습니다',
    kept: (who: string) =>
      `내가 쓴 내용은 그대로 있습니다. [그래도 저장]을 누르면 ${who} 관리자가 고친 내용이 내 내용으로 바뀝니다.`,
    latest: '최신 내용',
    list: '목록으로',
    mine: '내가 쓴 내용',
    same: '최신 내용과 다른 칸이 없습니다.',
    save: '그래도 저장',
    savedContent: (language: string) => `${language} 내용과`,
    savedShared: '주소 이름·이미지와',
    shared: '이 페이지의 주소 이름이나 이미지를',
    show: '최신 내용 보기',
    title: '다른 관리자가 먼저 고쳤습니다',
  },
}

export function useEditText() {
  const locale = useLocale()
  const timeZone = useQuery(siteQuery).data?.timeZone ?? 'Asia/Seoul'
  return {
    locale,
    text: TEXT[locale],
    time: (value: string) => editTime(value, timeZone),
  }
}

export const who = ({ edit }: ContentConflict) => edit.editedBy ?? ''
