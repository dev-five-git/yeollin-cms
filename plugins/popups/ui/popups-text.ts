import { shownText } from '@/components/shown/shown-text'
import type { Locale } from '@/lib/locale'

export const POPUP = { en: 'popup', ko: '팝업' }

const ko = {
  body: {
    error: '내용을 입력하세요.',
    label: '내용',
    placeholder: '내용을 입력하세요',
  },
  display: {
    atOnce: '한 번에',
    /** Where nothing stands next to it. */
    atOnceLabel: '한 번에 보이는 개수',
    advances: { off: '자동 넘김 안 함', on: '자동 넘김' },
    autoAdvance: '자동 넘김',
    count: (count: number) => `${count}개`,
    countUnit: '개',
    failed: '표시 방식을 저장하지 못했습니다. 다시 시도하세요.',
    help: "모바일에서는 항상 1개씩 보입니다. '오늘 하루 안 보기'와 닫기는 팝업마다가 아니라 팝업 묶음에 한 번만 붙습니다.",
    helpOthers:
      '모바일에서는 항상 1개씩 보입니다. 표시 방식은 최고 관리자가 바꿀 수 있습니다.',
    interval: '자동 넘김 간격',
    now: (count: number, seconds: number | null) =>
      `한 번에 ${count}개씩 보이고, ${seconds ? `${seconds}초마다 자동으로 넘어갑니다.` : '방문자가 직접 넘깁니다.'}`,
    saved: '표시 방식을 저장했습니다.',
    seconds: (seconds: number) => `${seconds}초`,
    secondsUnit: '초',
    title: '표시 방식',
  },
  empty: '아직 등록한 팝업이 없습니다',
  heading: {
    error: '제목을 입력하세요.',
    label: '제목',
    placeholder: '제목을 입력하세요',
  },
  imageError: '이미지를 고르세요.',
  kind: {
    image: '이미지',
    label: '내용 만들기',
    losesImage: {
      description:
        '미디어의 파일은 그대로 있습니다. 되돌리려면 저장하기 전에 [이미지]를 다시 고르세요.',
      title: '저장하면 고른 이미지와 대체 텍스트, 연결 주소가 지워집니다',
    },
    losesText: {
      description: '되돌리려면 저장하기 전에 [편집기]를 다시 고르세요.',
      title: '저장하면 편집기에 쓴 내용이 지워집니다',
    },
    text: '편집기',
  },
  linkPlaceholder: '예: /notice/parking 또는 https://…',
  locked: {
    alt: '제목과 대체 텍스트를 쓰면 체크할 수 있습니다. 체크한 번역만 사이트에 나갑니다.',
    both: '제목과 대체 텍스트를 쓰고 이미지를 고르면 체크할 수 있습니다. 체크한 번역만 사이트에 나갑니다.',
    image:
      '제목을 쓰고 이미지를 고르면 체크할 수 있습니다. 체크한 번역만 사이트에 나갑니다.',
    text: '제목과 내용을 모두 쓰면 체크할 수 있습니다. 체크한 번역만 사이트에 나갑니다.',
    title: '제목을 쓰면 체크할 수 있습니다. 체크한 번역만 사이트에 나갑니다.',
  },
  source: (owner: string) => `${owner} 제목이나 내용이 바뀌었습니다`,
  /** In an application without a media library. */
  unseen: {
    description: '내용을 쓰고 저장하면 편집기 팝업으로 바뀌어 다시 보입니다.',
    note: '이미지로 만든 팝업 · 사이트에 보이지 않음',
    title: '이미지로 만든 팝업이라 사이트에 보이지 않습니다',
  },
}

const en: typeof ko = {
  body: {
    error: 'Enter the text.',
    label: 'Text',
    placeholder: 'Enter the text',
  },
  display: {
    atOnce: 'At once',
    atOnceLabel: 'Popups at once',
    advances: { off: 'No autoplay', on: 'Autoplay' },
    autoAdvance: 'Autoplay',
    count: String,
    countUnit: '',
    failed: 'Could not save how popups show. Try again.',
    help: 'Phones always show one. "Do not show again today" and the button to close are there once for all popups, not on every one.',
    helpOthers: 'Phones always show one. Administrators can change this.',
    interval: 'Time until the next one',
    now: (count, seconds) =>
      `Shows ${count} at a time${seconds ? ` and moves to the next every ${seconds} seconds.` : ', and visitors move to the next themselves.'}`,
    saved: 'Saved how popups show.',
    seconds: (seconds) => `${seconds} seconds`,
    secondsUnit: ' s',
    title: 'How popups show',
  },
  empty: 'No popups yet',
  heading: {
    error: 'Enter a title.',
    label: 'Title',
    placeholder: 'Enter a title',
  },
  imageError: 'Choose an image.',
  kind: {
    image: 'Image',
    label: 'Make it from',
    losesImage: {
      description:
        'The file stays in the media library. To go back, choose "Image" again before you save.',
      title: 'Saving deletes the image, alternative text, and address',
    },
    losesText: {
      description: 'To go back, choose "Editor" again before you save.',
      title: 'Saving deletes the text from the editor',
    },
    text: 'Editor',
  },
  linkPlaceholder: 'Such as: /notice/parking or https://…',
  locked: {
    alt: 'Can be checked once the title and the alternative text are written. Only checked translations are on the site.',
    both: 'Can be checked once there are a title, an image, and its alternative text. Only checked translations are on the site.',
    image:
      'Can be checked once there are a title and an image. Only checked translations are on the site.',
    text: 'Can be checked once the title and the text are written. Only checked translations are on the site.',
    title:
      'Can be checked once the title is written. Only checked translations are on the site.',
  },
  source: (owner) => `The ${owner} title or text changed`,
  unseen: {
    description:
      'Write a text and save. That makes it a popup with a text, which the site shows again.',
    note: 'Made from an image · not on the site',
    title: 'The site does not show this popup, as it is made from an image',
  },
}

const words = (locale: Locale) => ({
  ...shownText(locale, POPUP),
  ...{ en, ko }[locale],
})
export type PopupsText = ReturnType<typeof words>
export const popupsText: (locale: Locale) => PopupsText = words
