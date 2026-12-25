import type { Locale } from '@/lib/locale'

import {
  type ContactName,
  type Mistake,
  MOST_LETTERS,
  type TextName,
} from './site-info'

type Labels = Record<ContactName | TextName, string>

const TEXT = {
  en: {
    contact: 'Contact',
    contactNote:
      'Anyone can see what you enter here. Do not enter personal phone numbers or email addresses.',
    count: (letters: number, most: number) => `${letters} / ${most} characters`,
    cut: 'The end may be cut off in search results.',
    enter: 'Enter a name',
    footer: 'Footer information',
    footerNote: 'Anyone can see what you enter here.',
    help: {
      name: `Used in the admin and on the site. Up to ${MOST_LETTERS.name} characters`,
      note: 'Anything else, such as opening hours',
      registrationNumber:
        'Business or organization registration number, 10 digits',
      searchDescription: 'Shown below the title in search results',
      searchTitle: 'The title shown in search results.',
      searchTitleOfOwner:
        'The title shown in search results. If empty, the site name is used.',
    },
    labels: {
      address: 'Address',
      copyright: 'Copyright',
      email: 'Email',
      fax: 'Fax',
      name: 'Site name',
      note: 'Additional text',
      organization: 'Organization',
      phone: 'Phone',
      registrationNumber: 'Registration number',
      representative: 'Representative',
      searchDescription: 'Description',
      searchTitle: 'Title',
    } satisfies Labels as Labels,
    languages: 'Languages',
    mistakes: {
      email: 'Check the format of the email address.',
      name: 'Enter the site name.',
      registrationNumber: 'Enter 10 digits.',
    } satisfies Record<Mistake, string> as Record<Mistake, string>,
    search: 'Search engines',
    site: 'Site',
    standIn: (owner: string) =>
      `Empty fields use the text shown in gray. The time zone, contact details, registration number, and menu setting are shared by all languages. Change them in the ${owner} tab.`,
    title: 'Basic information',
    zone: 'Time zone',
    zoneHelp:
      'Dates and times are shown in this time zone. Days begin and end by it as well.',
  },
  ko: {
    contact: '연락처',
    contactNote:
      '여기에 쓴 내용은 누구나 볼 수 있습니다. 개인 전화나 개인 이메일은 쓰지 마세요.',
    count: (letters: number, most: number) => `${letters} / ${most}자`,
    cut: '검색 결과에서 뒷부분이 잘릴 수 있습니다.',
    enter: '입력하세요',
    footer: '바닥글 정보',
    footerNote: '여기에 쓴 내용은 누구나 볼 수 있습니다.',
    help: {
      name: `관리자 화면과 사이트에 쓰입니다. 최대 ${MOST_LETTERS.name}자`,
      note: '통신판매업 신고번호나 운영 시간처럼 위에 없는 내용',
      registrationNumber: '사업자등록번호나 고유번호. 숫자 10자리',
      searchDescription: '검색 결과 제목 아래 보이는 문장',
      searchTitle: '검색 결과에 보이는 이름',
      searchTitleOfOwner:
        '검색 결과에 보이는 이름. 비우면 사이트 이름을 보냅니다.',
    },
    labels: {
      address: '주소',
      copyright: '저작권 문구',
      email: '이메일',
      fax: '팩스',
      name: '사이트 이름',
      note: '추가 문구',
      organization: '기관·회사 이름',
      phone: '전화',
      registrationNumber: '등록번호',
      representative: '대표자',
      searchDescription: '설명',
      searchTitle: '제목',
    },
    languages: '언어',
    mistakes: {
      email: '이메일 주소 형식이 맞는지 확인하세요.',
      name: '사이트 이름을 입력하세요.',
      registrationNumber: '숫자 10자리로 입력하세요.',
    },
    search: '검색엔진',
    site: '사이트',
    standIn: (owner: string) =>
      `비워 두면 흐리게 보이는 내용을 대신 보냅니다. 시간대, 연락처, 등록번호, 메뉴 표시는 모든 언어가 함께 쓰며 ${owner} 탭에서 바꿉니다.`,
    title: '기본 정보',
    zone: '시간대',
    zoneHelp:
      '날짜와 시각을 이 시간대로 보여 줍니다. 날짜가 바뀌는 시각도 이 시간대를 따릅니다.',
  },
}

export type BasicInfoText = (typeof TEXT)['en']

export const basicInfoText = (locale: Locale): BasicInfoText => TEXT[locale]
