import type { Locale } from '@/lib/locale'

const TEXT = {
  en: {
    alt: 'Alternative text',
    altHelp: 'Read out to people who cannot see the image.',
    altMissing:
      'Without an alternative text, screen readers skip this image. You can insert it like this.',
    cancel: 'Cancel',
    choose: 'Choose image',
    failed: 'Could not load the images. Try again.',
    insert: 'Insert',
    insertImage: 'Insert image',
    library: 'Media library',
    noImages: 'No images',
    retry: 'Try again',
    search: 'Search by file name',
    source: 'Where from',
    upload: 'Upload',
    uploadFailed: 'Could not upload the image. Try again.',
    uploadHint: (size: number) => `One image of up to ${size} MB`,
    uploading: 'Uploading',
    uploadNotice: 'Anyone who knows the address of an image can see it.',
  },
  ko: {
    alt: '대체 텍스트',
    altHelp: '이미지를 볼 수 없는 사용자에게 읽어 줍니다.',
    altMissing:
      '대체 텍스트가 비어 있어 화면 낭독기가 이 이미지를 건너뜁니다. 이대로 넣을 수 있습니다.',
    cancel: '취소',
    choose: '이미지 고르기',
    failed: '이미지를 불러오지 못했습니다. 다시 시도하세요.',
    insert: '넣기',
    insertImage: '이미지 넣기',
    library: '미디어 라이브러리',
    noImages: '이미지가 없습니다',
    retry: '다시 시도',
    search: '파일 이름으로 검색',
    source: '가져올 곳',
    upload: '새로 올리기',
    uploadFailed: '이미지를 올리지 못했습니다. 다시 시도하세요.',
    uploadHint: (size: number) => `이미지 하나, 최대 ${size}MB`,
    uploading: '올리는 중',
    uploadNotice: '올린 이미지는 주소를 아는 사람이면 누구나 볼 수 있습니다.',
  },
}

export const pickerText = (locale: Locale) => TEXT[locale]
