import type { Locale } from '@/lib/locale'

import type { ImportField, ImportProblem, Usernames } from './api'

const rows = (count: number) =>
  `${count.toLocaleString()} ${count === 1 ? 'row' : 'rows'}`

const TEXT = {
  en: {
    cancel: 'Cancel',
    check: 'Check again',
    checking: {
      note: 'Nobody is registered yet. If you cancel or close this, the check stops.',
      progress: (checked: number, total: number) =>
        `Checked ${checked.toLocaleString()} of ${total.toLocaleString()} people`,
    },
    columns: { field: 'Item', line: 'Row', reason: 'Reason' },
    errors: (count: number) => `${rows(count)} with errors`,
    failed: {
      text: 'The file is still here. Press Check again.',
      title: 'Could not check the file',
    },
    fields: {
      email: 'Email',
      name: 'Name',
      phone: 'Phone',
      username: 'Username',
    } satisfies Record<ImportField, string>,
    file: {
      choose: 'Choose a file',
      help: (most: number) =>
        `Every row of the .xlsx file is checked. You can register up to ${most.toLocaleString()} people at once.`,
      title: '2. Choose the file',
    },
    good: (count: number) => `${rows(count)} OK`,
    note: {
      text: 'They can sign in once they choose a password on your site. When they do so for the first time, they confirm that they are 14 or older and agree to the policies. They are of the default kind.',
      title: 'The new members get no email',
    },
    outdated: {
      text: 'Someone has joined with the same username or email. Check again to see the new result. You need not choose the file again.',
      title: 'Nobody was registered, as members have changed since the check',
    },
    over: {
      text: 'Files are deleted 30 minutes after the check, so that no personal data stays behind, and when the server starts again. Choose the file again.',
      title: 'The file is gone, so nobody was registered',
    },
    problem: ({ field, problem, repeats, sameAs }: ImportProblem) => {
      const name = field === 'username' ? 'username' : 'email'
      if (problem === 'missing') return 'It is empty'
      if (problem === 'taken') return `Someone has this ${name}`
      if (problem === 'repeated') {
        return repeats && repeats > 1
          ? `Same ${name} as row ${sameAs} and ${repeats - 1} more`
          : `Same ${name} as row ${sameAs}`
      }
      return {
        email: 'Check the format of the email',
        name: 'A name has up to 50 characters',
        phone: 'Check the phone number',
        username: 'A username has 4 to 32 small letters, digits, _ and -',
      }[field]
    },
    noPage: {
      text: (isAdmin: boolean) =>
        `The new members choose a password on that page. ${isAdmin ? 'Enter its address in the member settings first.' : 'Ask an administrator to enter its address in the member settings.'}`,
      title: 'Nobody can be registered without the page for a new password',
    },
    numbers: {
      text: 'If a zero is missing at the beginning, change the format of the cell to Text in Excel, enter the username again, and choose the file again. Nobody can change it later.',
      title: (count: number, lines: string) =>
        `${count.toLocaleString()} ${count === 1 ? 'username is' : 'usernames are'} stored as a number (${lines})`,
    },
    refused: {
      empty: {
        text: 'Enter people from the second row of the template, and choose the file again.',
        title: 'There is nobody in the file',
      },
      many: (most: number) => ({
        text: 'Split the file, and choose the parts one by one.',
        title: `You can register up to ${most.toLocaleString()} people at once`,
      }),
      other: {
        text: 'The names or the order of the columns are different. Get the template, copy the people into it, and choose that file.',
        title: 'The file does not follow the template',
      },
      sending: {
        text: 'Check your connection, and choose the file again.',
        title: 'Could not send the file',
      },
      type: {
        text: 'Get the template, copy the people into it, and choose that file.',
        title: 'Only .xlsx files are possible',
      },
    },
    register: (count: number, some: boolean) =>
      some ? `Register only ${rows(count)}` : `Register ${rows(count)}`,
    registered: (count: number) =>
      `Registered ${count.toLocaleString()} ${count === 1 ? 'member' : 'members'}.`,
    registerFailed:
      'Could not register. Nobody was registered. Try again shortly.',
    registering: 'Registering',
    returning: {
      text: 'They become members again if you register them. Make sure that they may. Otherwise delete these rows from the file and choose it again.',
      title: (count: number, lines: string) =>
        count === 1
          ? `1 person left while being restricted (${lines})`
          : `${count} people left while being restricted (${lines})`,
    },
    steps: ['Template', 'File', 'Result'],
    template: {
      get: 'Get the template',
      help: {
        chosen: 'Username, name, and email are required. Leave out passwords.',
        email: 'Name and email are required. Leave out passwords.',
      } satisfies Record<Usernames, string>,
      name: 'Members',
      title: '1. Get the template',
    },
    lines: (first: number[], more: number) =>
      `${first.length > 1 || more ? 'rows' : 'row'} ${first.join(', ')}${more ? ` and ${more} more` : ''}`,
    title: 'Import members with Excel',
    unknown:
      'It is not known whether they were registered. Look for them in the list.',
    unsure: 'Look again',
    unsureNote:
      'Could not find out whether they were registered. Check your connection and press [Look again].',
    upload: 'Choose another',
  },
  ko: {
    cancel: '취소',
    check: '다시 검사',
    checking: {
      note: '아직 등록된 회원은 없습니다. 취소하거나 창을 닫으면 검사를 멈춥니다.',
      progress: (checked: number, total: number) =>
        `${total.toLocaleString()}명 가운데 ${checked.toLocaleString()}명을 검사했습니다`,
    },
    columns: { field: '항목', line: '행', reason: '이유' },
    errors: (count: number) => `오류 ${count.toLocaleString()}행`,
    failed: {
      text: '올린 파일은 남아 있습니다. 다시 검사를 누르세요.',
      title: '파일을 검사하지 못했습니다',
    },
    fields: {
      email: '이메일',
      name: '이름',
      phone: '휴대폰',
      username: '아이디',
    },
    file: {
      choose: '파일 고르기',
      help: (most: number) =>
        `.xlsx 파일을 고르면 행마다 검사합니다. 한 번에 ${most.toLocaleString()}명까지 등록할 수 있습니다.`,
      title: '2. 파일 올리기',
    },
    good: (count: number) => `정상 ${count.toLocaleString()}행`,
    note: {
      text: '회원이 고객사 사이트에서 비밀번호를 재설정하면 로그인할 수 있습니다. 처음 로그인할 때 만 14세 이상인지 확인하고 약관에 동의합니다. 회원 유형은 기본 유형이 됩니다.',
      title: '등록한 회원에게 메일을 보내지 않습니다',
    },
    outdated: {
      text: '같은 아이디나 이메일로 가입한 회원이 생겼습니다. 다시 검사하면 바뀐 결과를 보여 줍니다. 파일은 다시 올리지 않아도 됩니다.',
      title: '검사한 뒤에 바뀐 회원이 있어 등록하지 않았습니다',
    },
    over: {
      text: '개인정보를 남겨 두지 않으려고 검사하고 30분이 지나면 지웁니다. 서버가 다시 켜져도 지워집니다. 파일을 다시 올리세요.',
      title: '올린 파일이 지워져 등록하지 않았습니다',
    },
    problem: ({ field, problem, repeats, sameAs }: ImportProblem) => {
      const name = field === 'username' ? '아이디' : '이메일'
      if (problem === 'missing') return '비어 있습니다'
      if (problem === 'taken') return `이미 쓰는 ${name}입니다`
      if (problem === 'repeated') {
        return repeats && repeats > 1
          ? `${sameAs}행 외 ${repeats - 1}행과 같은 ${name}입니다`
          : `${sameAs}행과 같은 ${name}입니다`
      }
      return {
        email: '이메일 주소 형식이 맞는지 확인하세요',
        name: '이름은 50자까지 쓸 수 있습니다',
        phone: '휴대폰 번호가 맞는지 확인하세요',
        username:
          '아이디는 영문 소문자, 숫자, 밑줄(_), 하이픈(-)으로 4~32자입니다',
      }[field]
    },
    noPage: {
      text: (isAdmin: boolean) =>
        `등록한 회원은 그 화면에서 비밀번호를 정합니다. ${isAdmin ? '회원 설정에서 주소를 먼저 넣으세요.' : '최고 관리자에게 회원 설정에서 주소를 넣어 달라고 요청하세요.'}`,
      title: '비밀번호 재설정 화면의 주소가 없어 등록할 수 없습니다',
    },
    numbers: {
      text: "맨 앞의 0이 빠졌으면 엑셀에서 그 칸을 '텍스트' 형식으로 바꾼 뒤 아이디를 다시 적어 올리세요. 등록한 뒤에는 바꿀 수 없습니다.",
      title: (count: number, lines: string) =>
        `숫자로 저장된 아이디가 ${count.toLocaleString()}개 있습니다 (${lines})`,
    },
    refused: {
      empty: {
        text: '양식의 둘째 줄부터 회원을 적은 뒤 다시 올리세요.',
        title: '적힌 회원이 없습니다',
      },
      many: (most: number) => ({
        text: '파일을 나눠 올리세요.',
        title: `한 번에 ${most.toLocaleString()}명까지 등록할 수 있습니다`,
      }),
      other: {
        text: '칸 이름이나 순서가 양식과 다릅니다. 양식을 받아 옮겨 적은 뒤 다시 올리세요.',
        title: '양식과 다른 파일입니다',
      },
      sending: {
        text: '인터넷 연결을 확인하고 파일을 다시 올리세요.',
        title: '파일을 올리지 못했습니다',
      },
      type: {
        text: '양식을 받아 옮겨 적은 뒤 다시 올리세요.',
        title: '.xlsx 파일만 올릴 수 있습니다',
      },
    },
    register: (count: number, some: boolean) =>
      some
        ? `정상 ${count.toLocaleString()}행만 등록`
        : `${count.toLocaleString()}명 등록`,
    registered: (count: number) =>
      `${count.toLocaleString()}명을 등록했습니다.`,
    registerFailed:
      '등록하지 못했습니다. 아무도 등록되지 않았습니다. 잠시 뒤 다시 시도하세요.',
    registering: '등록하는 중',
    returning: {
      text: '등록하면 다시 가입됩니다. 다시 가입해도 되는 회원인지 확인하세요. 등록하지 않으려면 파일에서 그 줄을 지우고 다시 올리세요.',
      title: (count: number, lines: string) =>
        `이용 제한 중에 탈퇴한 회원이 ${count}명 있습니다 (${lines})`,
    },
    steps: ['양식 받기', '파일 올리기', '검사 결과'],
    template: {
      get: '양식 받기',
      help: {
        chosen: '아이디, 이름, 이메일은 꼭 적습니다. 비밀번호는 적지 않습니다.',
        email: '이름, 이메일은 꼭 적습니다. 비밀번호는 적지 않습니다.',
      },
      name: '회원 일괄 등록 양식',
      title: '1. 양식 받기',
    },
    lines: (first: number[], more: number) =>
      more
        ? `${first[0]}행 외 ${first.length - 1 + more}행`
        : first.map((line) => `${line}행`).join(', '),
    title: '엑셀로 한 번에 등록',
    unknown:
      '등록 결과를 확인할 수 없습니다. 회원 목록에서 등록됐는지 확인하세요.',
    unsure: '다시 확인',
    unsureNote:
      '등록 결과를 확인하지 못했습니다. 인터넷 연결을 확인하고 [다시 확인]을 누르세요.',
    upload: '다시 올리기',
  },
}

export type ImportText = (typeof TEXT)['ko']

export const importText = (locale: Locale): ImportText => TEXT[locale]
