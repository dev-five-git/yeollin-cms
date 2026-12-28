import type { Locale } from '@/lib/locale'

import type { FieldKind } from './api'
import type { Reason } from './form-draft'

/** The object particle that follows a word. */
function objectOf(word: string) {
  const code = word.charCodeAt(word.length - 1) - 0xac00
  return code >= 0 && code < 11_172 && code % 28 === 0 ? '를' : '을'
}

const TEXT = {
  en: {
    actions: 'Actions',
    add: 'New form',
    addField: 'Add field',
    addOption: 'Add option',
    back: 'Back to the forms',
    cancel: 'Cancel',
    checking: 'Checking',
    check: (count: number) => `Check what you entered (${count})`,
    closed: 'Closed',
    columns: {
      form: 'Form',
      id: 'Public ID',
      responses: 'Responses',
      state: 'Status',
    },
    consent: {
      add: 'Add consent',
      body: (names: string[]) =>
        `The form asks for ${names.join(', ')}, but no field asks people to agree to the use of their personal data.`,
      note: 'If you may ask without consent, save it as it is.',
      save: 'Save anyway',
      title: 'There is no consent field',
    },
    consentLabel: 'What people agree to',
    copied: 'Copied the public ID.',
    copy: 'Copy public ID',
    copyFailed: 'Could not copy the public ID.',
    copyOf: (name: string) => `Copy the public ID of ${name}`,
    defaults: {
      consent: 'I agree to the collection and use of my personal data.',
      message: 'Thank you. We received your response.',
    },
    delete: 'Delete',
    deleted: 'Deleted the form.',
    deleteFailed: 'Could not delete the form. Try again.',
    deleteResponses: (count: number) =>
      `Its ${count === 1 ? 'response is' : `${count} responses are`} deleted as well. Download them as an Excel file first if you need them.`,
    deleteTitle: 'Delete this form?',
    description: 'Description',
    details: 'Full text',
    detailsHelp:
      'State the purpose, the data, how long you keep it, and the right to refuse with what follows from it.',
    edit: (name: string) => `Edit ${name}`,
    empty: 'No forms yet',
    errors: {
      address: 'Check the format of the email address.',
      consentMissing: 'Enter what people agree to.',
      detailsMissing: 'Enter the full text.',
      labelMissing: 'Enter a name for the field.',
      limit: 'Enter a number from 1 to 10,000.',
      messageMissing: 'Enter a message.',
      nameMissing: 'Enter a name for the form.',
      nameTaken: 'Another form has this name. Enter a different one.',
      noFields: 'Add at least one field.',
      optionMissing: 'Enter the option or remove it.',
      optionTwice: 'This option is there already.',
      tooManyAddresses: 'There can be up to 10 addresses.',
    } satisfies Record<Reason, string>,
    failed: 'Could not load the form',
    fields: 'Fields',
    fileCount: (count: number) => `${count} ${count === 1 ? 'file' : 'files'}`,
    files: 'Number of files',
    filesNote:
      'Images and documents of up to 10 MB each, and 20 MB in one response.',
    hint: 'Hint',
    kind: 'Kind',
    kinds: {
      checkbox: 'Checkbox (older kind)',
      consent: 'Consent',
      date: 'Date',
      email: 'Email',
      file: 'File',
      multiselect: 'Choice (several)',
      number: 'Number',
      phone: 'Phone number',
      select: 'Choice (one)',
      text: 'Short text',
      textarea: 'Long text',
    } satisfies Record<FieldKind, string>,
    label: 'Name of the field',
    labelHint: 'Enter a name for the field',
    language: 'Language of the message',
    limit: 'Responses per hour',
    limitHelp: 'How many the form takes from everyone within an hour.',
    limitUnit: 'per hour',
    menuOf: (name: string) => `More for ${name}`,
    message: 'Message after sending',
    moved: (name: string, place: number) => `${name} is now number ${place}.`,
    moveHelp: 'Drag it, or press the up and down arrow keys.',
    moveOf: (name: string) => `Move ${name}`,
    name: 'Name of the form',
    nameHint: 'Enter a name for the form',
    needsCheck: 'Needs attention',
    newForm: 'New form',
    noFields: 'No fields yet',
    notify: {
      forAdmins: {
        needsPassword:
          'Enter the password again in Plugins > Mail [Settings]. You can write the addresses before.',
        notSetUp:
          'Connect one in Plugins > Mail [Settings]. You can write the addresses before.',
      },
      forOthers: {
        needsPassword: 'No mails can be sent now.',
        notSetUp: 'Mails cannot be sent yet.',
        text: 'Ask a super administrator to set up mails. You can write the addresses before.',
      },
      help: 'They get a mail for every new response. Write one address in each line, or none to send no mails. What people answered is not in the mail.',
      label: 'Notify by mail',
      needsPassword: 'No mails can be sent now',
      notSetUp: 'Mails are only sent once a mail server is connected.',
    },
    open: 'Accept responses',
    openHelp: 'If it is off, the form takes no new responses.',
    openSwitch: 'Take responses through the public API',
    openWords: {
      off: 'Takes no new responses',
      on: 'Takes responses through the public API',
    },
    option: 'Option',
    optional: '(optional)',
    optionOf: (place: number) => `Option ${place}`,
    options: 'Options',
    period: {
      endless: {
        text: 'They are not deleted, even after the time that people agreed to. Choose a period.',
        title: 'Responses stay for good',
      },
      first: {
        none: 'Also applies to existing responses',
        stays:
          'Scheduled dates stay the same even if you change the period later.',
        text: 'This also applies to existing responses. Once you save, they are deleted at the next 3 a.m., which cannot be undone.',
        title: (count: number) =>
          count === 1
            ? 'The period of 1 response is over, so it is deleted'
            : `The period of ${count.toLocaleString()} responses is over, so they are deleted`,
      },
      help: 'It counts from the day of the response. Choose the same period as in the text that people agree to.',
      label: 'How long responses stay',
      lockedHelp:
        'It counts from the day of the response. There are responses, so only a super administrator can change it.',
      ofSite: (period: string) => `As in Data disposal (${period})`,
      ofSiteShort: 'As in Data disposal',
      off: {
        text: 'Only responses that come in after you save stay until someone deletes them.',
        title: (count: number) =>
          count === 1
            ? 'The 1 response that is due is still deleted on its day'
            : `The ${count.toLocaleString()} responses that are due are still deleted on their day`,
      },
      outrun: {
        others: 'Press [Save] again to save the rest.',
        text: 'It is back to the saved period.',
        title:
          'A response came in meanwhile, so the period could not be changed',
      },
      planned: {
        text: 'The new period is for responses that come in after you save.',
        title: (count: number) =>
          count === 1
            ? 'The 1 response that is due keeps its day'
            : `The ${count.toLocaleString()} responses that are due keep their days`,
      },
      stopped: 'Not saved yet. Read the note and press [Save] again.',
      unset: 'not deleted',
    },
    receiving: 'Open',
    remove: (name: string) => `Delete ${name}`,
    removeOption: (place: number) => `Remove option ${place}`,
    required: 'Required',
    requiredSwitch: 'Required',
    requiredWords: { off: 'Optional', on: 'Required' },
    responses: (count: number) =>
      `${count.toLocaleString()} ${count === 1 ? 'response' : 'responses'}`,
    save: 'Save',
    saved: 'Saved.',
    saveFailed: 'Could not save. Try again.',
    search: 'Search by form name',
    settings: 'Settings',
    states: {
      complete: 'Complete',
      draft: 'In progress',
      missing: 'Not written',
      outdated: 'Outdated',
    },
    title: 'Forms',
    tooManyFields: 'A form has at most 20 fields.',
    total: (count: number) => `${count.toLocaleString()} total`,
    undone: 'This cannot be undone.',
    unnamed: '(no name)',
    view: 'Responses',
    viewOf: (name: string) => `Responses of ${name}`,
  },
  ko: {
    actions: '동작',
    add: '폼 만들기',
    addField: '항목 추가',
    addOption: '선택지 추가',
    back: '폼 목록으로',
    cancel: '취소',
    checking: '확인하는 중',
    check: (count: number) => `입력 내용을 확인하세요 (${count}개)`,
    closed: '닫힘',
    columns: {
      form: '폼',
      id: '공개 ID',
      responses: '응답',
      state: '제출 받기',
    },
    consent: {
      add: '동의 항목 추가',
      body: (names: string[]) => {
        const list = names.join(', ')
        return `${list}${objectOf(list)} 받는데 개인정보 수집 동의를 받는 항목이 없습니다.`
      },
      note: '동의 없이 받아도 되는 경우라면 그대로 저장하세요.',
      save: '그대로 저장',
      title: '동의 항목이 없습니다',
    },
    consentLabel: '동의 문구',
    copied: '공개 ID를 복사했습니다.',
    copy: '공개 ID 복사',
    copyFailed: '공개 ID를 복사하지 못했습니다.',
    copyOf: (name: string) => `${name} 공개 ID 복사`,
    defaults: {
      consent: '개인정보 수집·이용에 동의합니다.',
      message: '제출했습니다. 감사합니다.',
    },
    delete: '삭제',
    deleted: '폼을 삭제했습니다.',
    deleteFailed: '폼을 삭제하지 못했습니다. 다시 시도해 주세요.',
    deleteResponses: (count: number) =>
      `응답 ${count}건도 함께 삭제됩니다. 응답이 필요하면 먼저 엑셀로 내려받으세요.`,
    deleteTitle: '폼을 삭제할까요?',
    description: '설명',
    details: '자세한 내용',
    detailsHelp:
      '수집 목적, 항목, 보유 기간, 거부할 권리와 불이익을 모두 적으세요.',
    edit: (name: string) => `${name} 편집`,
    empty: '아직 만든 폼이 없습니다',
    errors: {
      address: '이메일 주소 형식이 맞는지 확인하세요.',
      consentMissing: '동의 문구를 입력하세요.',
      detailsMissing: '자세한 내용을 입력하세요.',
      labelMissing: '항목 이름을 입력하세요.',
      limit: '1~10,000건 사이로 입력하세요.',
      messageMissing: '완료 문구를 입력하세요.',
      nameMissing: '폼 이름을 입력하세요.',
      nameTaken: '이미 쓰고 있는 폼 이름입니다. 다른 이름을 입력하세요.',
      noFields: '입력 항목을 하나 이상 넣으세요.',
      optionMissing: '선택지를 입력하거나 빼세요.',
      optionTwice: '같은 선택지가 이미 있습니다.',
      tooManyAddresses: '주소는 10개까지 넣을 수 있습니다.',
    } satisfies Record<Reason, string>,
    failed: '폼을 불러오지 못했습니다',
    fields: '입력 항목',
    fileCount: (count: number) => `${count}개`,
    files: '받을 파일 수',
    filesNote:
      '이미지와 문서를 파일 하나에 10MB까지 받습니다. 응답 하나에 합쳐서 20MB까지입니다.',
    hint: '안내 글',
    kind: '종류',
    kinds: {
      checkbox: '체크(예전 종류)',
      consent: '동의',
      date: '날짜',
      email: '이메일',
      file: '파일',
      multiselect: '선택(여러 개)',
      number: '숫자',
      phone: '전화번호',
      select: '선택(하나)',
      text: '짧은 글',
      textarea: '긴 글',
    } satisfies Record<FieldKind, string>,
    label: '항목 이름',
    labelHint: '항목 이름을 입력하세요',
    language: '완료 문구의 언어',
    limit: '시간당 제출 제한',
    limitHelp: '폼 전체에서 1시간 동안 받을 응답 수입니다.',
    limitUnit: '건 / 1시간',
    menuOf: (name: string) => `${name} 더 보기`,
    message: '완료 문구',
    moved: (name: string, place: number) =>
      `${name}: ${place}번째로 옮겼습니다.`,
    moveHelp: '끌거나 위·아래 화살표 키로 옮깁니다.',
    moveOf: (name: string) => `${name} 순서 바꾸기`,
    name: '폼 이름',
    nameHint: '폼 이름을 입력하세요',
    needsCheck: '확인 필요',
    newForm: '새 폼',
    noFields: '아직 입력 항목이 없습니다',
    notify: {
      forAdmins: {
        needsPassword:
          '플러그인 > 메일 [설정]에서 비밀번호를 다시 넣어 주세요. 주소는 미리 적어 둘 수 있습니다.',
        notSetUp:
          '플러그인 > 메일 [설정]에서 연결하세요. 주소는 미리 적어 둘 수 있습니다.',
      },
      forOthers: {
        needsPassword: '지금 메일을 보낼 수 없습니다.',
        notSetUp: '아직 메일을 보낼 수 없습니다.',
        text: '최고 관리자에게 메일 설정을 부탁하세요. 주소는 미리 적어 둘 수 있습니다.',
      },
      help: '새 응답이 들어오면 메일로 알립니다. 한 줄에 하나씩 쓰고, 비우면 보내지 않습니다. 응답 내용은 메일에 넣지 않습니다.',
      label: '알림 받을 주소',
      needsPassword: '지금 메일을 보낼 수 없습니다',
      notSetUp: '메일 서버를 연결해야 알림이 나갑니다.',
    },
    open: '공개 허용',
    openHelp: '끄면 새 응답을 받지 않습니다.',
    openSwitch: '공개 API로 제출 받기',
    openWords: { off: '새 응답 받지 않음', on: '공개 API로 제출 받음' },
    option: '선택지',
    optional: '(선택)',
    optionOf: (place: number) => `선택지 ${place}`,
    options: '선택지',
    period: {
      endless: {
        text: '동의 문구에 적은 기간이 지나도 지워지지 않습니다. 기간을 정하세요.',
        title: '응답이 계속 남습니다',
      },
      first: {
        none: '이미 있는 응답에도 적용합니다',
        stays: '정해진 예정일은 나중에 기간을 바꿔도 그대로입니다.',
        text: '이미 있는 응답에도 적용합니다. 저장하면 다음 새벽 3시에 파기하고, 되돌릴 수 없습니다.',
        title: (count: number) =>
          `기간이 지난 응답 ${count.toLocaleString()}건을 파기합니다`,
      },
      help: '제출한 날부터 셉니다. 동의 문구에 적은 보유 기간과 같게 정하세요.',
      label: '응답 보관 기간',
      lockedHelp:
        '제출한 날부터 셉니다. 응답이 있어 최고 관리자만 바꿀 수 있습니다.',
      ofSite: (period: string) => `개인정보 파기 설정 따름 (${period})`,
      ofSiteShort: '개인정보 파기 설정 따름',
      off: {
        text: '저장한 뒤 들어오는 응답만 자동으로 파기하지 않습니다.',
        title: (count: number) =>
          `이미 예정된 응답 ${count.toLocaleString()}건은 예정일에 파기합니다`,
      },
      outrun: {
        others: '[저장]을 다시 누르면 다른 내용은 저장됩니다.',
        text: '저장된 기간으로 되돌렸습니다.',
        title: '그사이 응답이 들어와 기간은 바꾸지 못했습니다',
      },
      planned: {
        text: '바꾼 기간은 저장한 뒤 들어오는 응답부터 적용됩니다.',
        title: (count: number) =>
          `이미 잡힌 파기 예정 ${count.toLocaleString()}건은 바뀌지 않습니다`,
      },
      stopped:
        '아직 저장하지 않았습니다. 안내를 확인하고 [저장]을 다시 누르세요.',
      unset: '파기하지 않음',
    },
    receiving: '받는 중',
    remove: (name: string) => `${name} 삭제`,
    removeOption: (place: number) => `선택지 ${place} 빼기`,
    required: '필수',
    requiredSwitch: '필수로 받기',
    requiredWords: { off: '선택으로 받기', on: '필수로 받기' },
    responses: (count: number) => `응답 ${count.toLocaleString()}건`,
    save: '저장',
    saved: '저장했습니다.',
    saveFailed: '저장하지 못했습니다. 다시 시도해 주세요.',
    search: '폼 이름으로 검색',
    settings: '설정',
    states: {
      complete: '완료',
      draft: '작성 중',
      missing: '미작성',
      outdated: '원문 바뀜',
    },
    title: '폼',
    tooManyFields: '입력 항목은 20개까지 넣을 수 있습니다.',
    total: (count: number) => `총 ${count.toLocaleString()}개`,
    undone: '삭제하면 되돌릴 수 없습니다.',
    unnamed: '(이름 없음)',
    view: '응답 보기',
    viewOf: (name: string) => `${name} 응답 보기`,
  },
}

export type FormText = (typeof TEXT)['ko']

export const formText = (locale: Locale): FormText => TEXT[locale]

/** Texts that visitors read start in the language of the site. */
export const defaultsFor = (owner: string) =>
  TEXT[owner === 'ko' ? 'ko' : 'en'].defaults
