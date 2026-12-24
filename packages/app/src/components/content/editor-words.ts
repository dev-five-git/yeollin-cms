import type { Locale } from '@/lib/locale'

import { particle } from './list-words'

const LABELS: Record<Locale, Record<string, string>> = {
  en: { body: 'Body', excerpt: 'Summary', slug: 'Slug', title: 'Title' },
  ko: { body: '본문', excerpt: '요약', slug: '주소 이름', title: '제목' },
}

/** Words of the editor. `name` is the collection, such as 페이지. */
export function editorWords(locale: Locale, name: string) {
  if (locale === 'en') {
    return {
      alt: 'Alternative text',
      altError: 'Enter the alternative text.',
      altHelp: 'Read out to people who cannot see the image.',
      altPlaceholder: 'Enter a description',
      altWarning:
        'Without an alternative text, screen readers skip this image. You can save it like this.',
      back: `To ${name}`,
      cancel: 'Cancel',
      change: 'Change',
      check: (count: number) => `Check what you entered (${count})`,
      complete: 'Translation complete',
      completeError:
        'Enter it, or turn off "Translation complete" to leave it empty.',
      completeHelp:
        'Only checked translations are on the site. It applies once you save.',
      completeLocked: (image: boolean) =>
        `Can be checked once the ${image ? 'title, body, and alternative text' : 'title and body'} are written. Only checked translations are on the site.`,
      deleted: 'Deleted.',
      deleteFailed: 'Could not delete. Try again.',
      draftOnly: 'Not published yet',
      failed: 'Could not save. Check the network connection and try again.',
      first: 'First published',
      image: 'Main image',
      imageAdded: 'There is a new main image',
      imageAddedNote: (time: string, language: string) =>
        `Write the ${language} alternative text for the image added at ${time} and save.`,
      imageClears:
        'Saving empties the alternative text of the other languages.',
      imageElsewhere: (language: string) =>
        `Every language uses this image. It can be changed in the ${language} tab.`,
      imageMissing: 'No image chosen yet',
      imageMissingElsewhere: (language: string) =>
        `Choose an image in the ${language} tab to write the alternative text.`,
      info: 'Publication',
      label: (field: string) => LABELS.en[field] ?? field,
      languages: 'Languages',
      last: 'Last saved',
      loadFailed: 'Could not load it',
      menu: 'More actions',
      new: `New: ${name}`,
      notSaved: 'Not saved yet',
      oldSlugs: 'Old addresses',
      oldSlugsHelp:
        'The site learns the present address when it asks for these.',
      oldSlugUntil: (day: string) => `Used until ${day}`,
      optional: '(optional)',
      pick: 'Choose image',
      placeholders: {
        body: 'Enter the body',
        excerpt: 'A short description for lists and search results',
        slug: 'Such as: /about',
        title: 'Enter the title',
      } as Record<string, string>,
      publish: 'Publish',
      published: 'Published.',
      remove: 'Remove',
      removeOldSlug: (slug: string) => `Remove ${slug}`,
      required: (field: string, language: string) =>
        `Enter the ${(LABELS.en[field] ?? field).toLowerCase()}. Publishing needs a ${language} title and body.`,
      retry: 'Try again',
      save: 'Save',
      saved: 'Saved.',
      savedButChanged: (language: string) =>
        `Saved. The ${language} original changed again while you translated, so check it once more.`,
      slugChanged: 'Change the address?',
      slugChangedNote:
        'It is published, so people who follow the old address may not find it.',
      slugElsewhere: (language: string) =>
        `Every language uses this address. It can be changed in the ${language} tab.`,
      slugError: 'Use only small letters, numbers, and hyphens (-).',
      slugMissing: 'Enter a slug.',
      slugHelp: 'Only small letters, numbers, and hyphens (-).',
      slugShared: 'Every language uses it.',
      slugNew: 'New address',
      slugOld: 'Old address',
      slugOldTaken: (title: string) =>
        `This is an old address of "${title}". It is free once removed there.`,
      slugRemember: 'Remember the old address',
      slugRememberHelp:
        'The site learns the new address when it asks for the old one. Sending visitors there is up to the site.',
      slugTaken: 'This slug is taken. Enter another one.',
      sourceAndImage: (language: string) =>
        `The ${language} original changed and there is a new main image`,
      sourceAndImageNote: (time: string, language: string) =>
        `Match the translation to the original and image changed at ${time}, write the ${language} alternative text, and save.`,
      sourceChanged: (language: string) => `The ${language} original changed`,
      sourceChangedNote: (time: string) =>
        `Match the translation to the original changed at ${time} and save. If there is nothing to change, just save.`,
      status: 'Status',
      translation: (language: string) => `${language} translation`,
      unpublish: 'Unpublish',
      unpublished: 'Unpublished.',
      unpublishFailed: 'Could not unpublish. Try again.',
      unpublishNote: 'The site stops showing it at once.',
      unpublishNote2: 'It stays as a draft and can be published again.',
      unpublishTitle: 'Unpublish?',
    }
  }
  return {
    alt: '대체 텍스트',
    altError: '대체 텍스트를 입력하세요.',
    altHelp: '이미지를 볼 수 없는 사용자에게 읽어 줍니다.',
    altPlaceholder: '설명을 입력하세요',
    altWarning:
      '대체 텍스트가 비어 있어 화면 낭독기가 이 이미지를 건너뜁니다. 이대로 저장할 수 있습니다.',
    back: `${name} 목록으로`,
    cancel: '취소',
    change: '바꾸기',
    check: (count: number) => `입력 내용을 확인하세요 (${count}개)`,
    complete: '번역 완료',
    completeError: '입력하거나, 비워 두려면 번역 완료를 끄세요.',
    completeHelp: '체크한 번역만 사이트에 나갑니다. 저장하면 적용됩니다.',
    completeLocked: (image: boolean) =>
      `제목과 본문${image ? ', 대체 텍스트' : ''}${image ? '를' : '을'} 모두 쓰면 체크할 수 있습니다. 체크한 번역만 사이트에 나갑니다.`,
    deleted: '삭제했습니다.',
    deleteFailed: '삭제하지 못했습니다. 다시 시도하세요.',
    draftOnly: '아직 게시하지 않음',
    failed: '저장하지 못했습니다. 네트워크 연결을 확인한 뒤 다시 시도하세요.',
    first: '처음 게시',
    image: '대표 이미지',
    imageAdded: '대표 이미지가 새로 들어갔습니다',
    imageAddedNote: (time: string, language: string) =>
      `${time}에 넣은 이미지에 맞춰 ${language} 대체 텍스트를 쓰고 저장하세요.`,
    imageClears: '저장하면 다른 언어의 대체 텍스트는 비워집니다.',
    imageElsewhere: (language: string) =>
      `모든 언어가 함께 쓰는 이미지입니다. ${language} 탭에서 바꿀 수 있습니다.`,
    imageMissing: '아직 고른 이미지가 없습니다',
    imageMissingElsewhere: (language: string) =>
      `${language} 탭에서 이미지를 고르면 대체 텍스트를 쓸 수 있습니다.`,
    info: '게시 정보',
    label: (field: string) => LABELS.ko[field] ?? field,
    languages: '언어',
    last: '마지막 저장',
    loadFailed: '내용을 불러오지 못했습니다',
    menu: '더 보기',
    new: `새 ${name}`,
    notSaved: '아직 저장하지 않음',
    oldSlugs: '옛 주소',
    oldSlugsHelp: '사이트가 이 주소를 찾으면 지금 주소를 알려 줍니다.',
    oldSlugUntil: (day: string) => `${day}까지 사용`,
    optional: '(선택)',
    pick: '이미지 고르기',
    placeholders: {
      body: '본문을 입력하세요',
      excerpt: '목록과 검색 결과에 보일 짧은 설명',
      slug: '예: /about',
      title: '제목을 입력하세요',
    } as Record<string, string>,
    publish: '게시',
    published: '게시했습니다.',
    remove: '빼기',
    removeOldSlug: (slug: string) => `${slug} 빼기`,
    required: (field: string, language: string) =>
      `${particle(LABELS.ko[field] ?? field, '을', '를')} 입력하세요. ${language} 제목과 본문이 있어야 게시할 수 있습니다.`,
    retry: '다시 시도',
    save: '저장',
    saved: '저장했습니다.',
    savedButChanged: (language: string) =>
      `저장했습니다. 번역하는 동안 ${language} 원문이 또 바뀌었으니 다시 확인하세요.`,
    slugChanged: `${name} 주소를 바꿀까요?`,
    slugChangedNote: `게시된 ${particle(name, '이라', '라')}, 바꾸면 옛 주소로 들어온 사람이 이 ${particle(name, '을', '를')} 찾지 못할 수 있습니다.`,
    slugElsewhere: (language: string) =>
      `모든 언어가 함께 쓰는 주소입니다. ${language} 탭에서 바꿀 수 있습니다.`,
    slugError: '영문 소문자·숫자·하이픈(-)만 쓸 수 있습니다.',
    slugMissing: '주소 이름을 입력하세요.',
    slugHelp: '영문 소문자·숫자·하이픈(-)만 쓸 수 있습니다.',
    slugShared: '모든 언어가 함께 씁니다.',
    slugNew: '새 주소',
    slugOld: '옛 주소',
    slugOldTaken: (title: string) =>
      `'${title}' ${name}의 옛 주소입니다. 그 ${name}에서 빼면 쓸 수 있습니다.`,
    slugRemember: '옛 주소 기억하기',
    slugRememberHelp:
      '사이트가 옛 주소를 찾으면 새 주소를 알려 줍니다. 방문자를 새 주소로 보내는 것은 사이트에서 처리합니다.',
    slugTaken: '이미 쓰고 있는 주소 이름입니다. 다른 이름을 입력하세요.',
    sourceAndImage: (language: string) =>
      `${language} 원문이 바뀌고 대표 이미지가 새로 들어갔습니다`,
    sourceAndImageNote: (time: string, language: string) =>
      `${time}에 바뀐 원문과 이미지에 맞춰 번역을 고치고 ${language} 대체 텍스트를 쓴 뒤 저장하세요.`,
    sourceChanged: (language: string) => `${language} 원문이 바뀌었습니다`,
    sourceChangedNote: (time: string) =>
      `${time}에 바뀐 원문에 맞춰 번역을 고치고 저장하세요. 고칠 것이 없으면 그대로 저장하면 됩니다.`,
    status: '상태',
    translation: (language: string) => `${language} 번역`,
    unpublish: '게시 내리기',
    unpublished: '게시를 내렸습니다.',
    unpublishFailed: '게시를 내리지 못했습니다. 다시 시도하세요.',
    unpublishNote: `사이트에서 이 ${particle(name, '이', '가')} 바로 보이지 않습니다.`,
    unpublishNote2: '쓴 내용은 초안으로 남아 다시 게시할 수 있습니다.',
    unpublishTitle: '게시를 내릴까요?',
  }
}

export type EditorWords = ReturnType<typeof editorWords>
