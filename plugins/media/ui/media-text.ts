import { formatNames } from '@/lib/files'
import type { Locale } from '@/lib/locale'

const TEXT = {
  en: {
    allKinds: 'All formats',
    alt: 'Alternative text',
    altSaved: 'Saved the alternative text.',
    altFailed: 'Could not save the alternative text. Try again.',
    cancel: 'Cancel',
    cancelUpload: (name: string) => `Cancel uploading ${name}`,
    close: 'Close details',
    copied: 'Copied the reference.',
    copy: 'Copy reference',
    copyFailed: 'Could not copy. Select the reference and copy it yourself.',
    delete: 'Delete',
    deleted: 'Deleted the file.',
    deleteFailed: 'Could not delete the file. Try again.',
    deleteNote: ' Until then, its address does not open.',
    deleteTitle: 'Delete this file?',
    drop: 'Drop files here to upload',
    download: 'Download',
    dropHint: 'You can also drop files on this page.',
    empty: 'No files yet',
    failures: (count: number) =>
      `Could not upload ${count} ${count === 1 ? 'file' : 'files'}.`,
    format: 'Format',
    formats: {
      document: (megabytes: number) =>
        `Documents: ${formatNames('document')}, up to ${megabytes}MB per file`,
      image: (megabytes: number) =>
        `Images: ${formatNames('image')}, up to ${megabytes}MB per file`,
    },
    kind: 'Format',
    kinds: { document: 'Documents', image: 'Images' },
    leaving: {
      description: 'Files that are not uploaded yet will be left out.',
      leave: 'Leave',
      stay: 'Keep uploading',
      title: 'Files are still uploading',
    },
    more: (count: number) => `and ${count} more`,
    noUses: 'Not used',
    notice:
      'Anyone who knows the address of a file can see it. Do not upload files with personal data.',
    open: 'Open',
    openInNewTab: 'Open in a new tab',
    partly: (done: number, left: number) =>
      `Uploaded ${done}. Could not upload ${left}.`,
    reasons: {
      empty: 'empty file',
      failed: 'upload failed',
      large: (megabytes: number) => `over ${megabytes}MB`,
      old: (format: string) => `save it as ${format} and upload it again`,
      type: 'format not supported',
    },
    reference: 'Reference',
    referenceHelp:
      'Points to this file in the editor and the public API. It stays the same if the file is renamed.',
    retry: 'Try again',
    save: 'Save',
    search: 'Search by file name',
    size: 'Size',
    title: 'Media',
    total: (count: number, size: string) =>
      `${count.toLocaleString()} ${count === 1 ? 'file' : 'files'}${size && ` · ${size}`}`,
    untitled: '(No title)',
    upload: 'Upload files',
    uploaded: (count: number) =>
      `Uploaded ${count} ${count === 1 ? 'file' : 'files'}.`,
    uploadedAt: 'Uploaded',
    uploading: (percent: number) => `Uploading ${percent}%`,
    use: (collection: string, count: number) => `${collection} (${count})`,
    used: {
      document: (uses: string) =>
        `Used in ${uses}. The file no longer opens there if you delete it.`,
      image: (uses: string) =>
        `Used in ${uses}. The image disappears there if you delete it.`,
    },
    uses: 'Used in',
    usesFailed: 'Could not check where the file is used.',
    waiting: 'Waiting',
  },
  ko: {
    allKinds: '형식 전체',
    alt: '대체 텍스트',
    altSaved: '대체 텍스트를 저장했습니다.',
    altFailed: '대체 텍스트를 저장하지 못했습니다. 다시 시도하세요.',
    cancel: '취소',
    cancelUpload: (name: string) => `${name} 올리기 취소`,
    close: '상세 닫기',
    copied: '참조 주소를 복사했습니다.',
    copy: '참조 복사',
    copyFailed: '복사하지 못했습니다. 주소를 직접 선택해 복사하세요.',
    delete: '삭제',
    deleted: '파일을 삭제했습니다.',
    deleteFailed: '파일을 삭제하지 못했습니다. 다시 시도하세요.',
    deleteNote: ' 그동안 파일 주소로도 열리지 않습니다.',
    deleteTitle: '파일을 삭제할까요?',
    drop: '여기에 놓으면 올라갑니다',
    download: '내려받기',
    dropHint: '파일을 이 화면에 끌어다 놓아도 됩니다.',
    empty: '아직 올린 파일이 없습니다',
    failures: (count: number) => `파일 ${count}개를 올리지 못했습니다.`,
    format: '형식',
    formats: {
      document: (megabytes: number) =>
        `문서 ${formatNames('document')}, 파일당 ${megabytes}MB까지`,
      image: (megabytes: number) =>
        `이미지 ${formatNames('image')}, 파일당 ${megabytes}MB까지`,
    },
    kind: '형식',
    kinds: { document: '문서', image: '이미지' },
    leaving: {
      description: '나가면 아직 올리지 않은 파일은 올라가지 않습니다.',
      leave: '나가기',
      stay: '계속 올리기',
      title: '파일을 올리는 중입니다',
    },
    more: (count: number) => `외 ${count}곳`,
    noUses: '없음',
    notice:
      '올린 파일은 주소를 아는 사람이면 누구나 볼 수 있습니다. 개인정보가 든 파일은 올리지 마세요.',
    open: '열기',
    openInNewTab: '새 탭에서 열기',
    partly: (done: number, left: number) =>
      `파일 ${done}개를 올렸고, ${left}개는 올리지 못했습니다.`,
    reasons: {
      empty: '빈 파일',
      failed: '올리다가 실패',
      large: (megabytes: number) => `${megabytes}MB 초과`,
      old: (format: string) => `${format}로 다시 저장해 올리세요`,
      type: '올릴 수 없는 형식',
    },
    reference: '참조 주소',
    referenceHelp:
      '편집기와 공개 API에서 이 파일을 가리키는 주소입니다. 파일 이름을 바꿔도 그대로입니다.',
    retry: '다시 시도',
    save: '저장',
    search: '파일 이름으로 검색',
    size: '크기',
    title: '미디어',
    total: (count: number, size: string) =>
      `총 ${count.toLocaleString()}개${size && ` · ${size}`}`,
    untitled: '(제목 없음)',
    upload: '파일 올리기',
    uploaded: (count: number) => `파일 ${count}개를 올렸습니다.`,
    uploadedAt: '올린 날짜',
    uploading: (percent: number) => `올리는 중 ${percent}%`,
    use: (collection: string, count: number) => `${collection} ${count}곳`,
    used: {
      document: (uses: string, only?: string) =>
        `${uses}에서 쓰고 있습니다. 삭제하면 ${only ? `그 ${only}` : '그곳'}에서 파일을 열 수 없습니다.`,
      image: (uses: string, only?: string) =>
        `${uses}에서 쓰고 있습니다. 삭제하면 ${only ? `그 ${only}` : '그곳'}에서 이미지가 보이지 않습니다.`,
    },
    uses: '쓰는 곳',
    usesFailed: '쓰는 곳을 확인하지 못했습니다.',
    waiting: '기다리는 중',
  },
}

export const mediaText = (locale: Locale): MediaText => TEXT[locale]
export type MediaText = (typeof TEXT)['ko']
