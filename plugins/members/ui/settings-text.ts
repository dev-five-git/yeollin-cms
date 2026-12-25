import type { Locale } from '@/lib/locale'
import { listed, listedInEnglish, toward } from '@/lib/particles'

import type { Service } from './api'
import { MOST_KINDS } from './settings-api'

interface ServiceWords {
  /** Where to enter the address that people come back to. */
  callback: string
  clientId: { help: string; label: string }
  /** What to turn on there. */
  received: string
  receivedItems: string
  secret: { label: string }
}

const people = (count: number) =>
  `${count.toLocaleString()} ${count === 1 ? 'member' : 'members'}`

const TEXT = {
  en: {
    add: 'Add',
    addKind: {
      confirm: 'Add',
      edit: 'Change the kind',
      name: 'Name',
      nameExample: 'e.g. Teacher',
      nameHelp:
        'Only administrators see it. New members are always of the default kind.',
      nameMissing: 'Enter a name.',
      nameTaken: 'There is a kind with this name.',
      save: 'Save',
      slug: 'Name in the public API',
      slugExample: 'e.g. teacher',
      slugFormat: 'Use small letters, digits, and hyphens (-) only.',
      slugHelp:
        'Your site tells kinds apart by it. Use small letters, digits, and hyphens (-). Nobody can change it later.',
      slugLocked: 'Nobody can change it, as your site tells kinds apart by it.',
      slugMissing: 'Enter a name for the public API.',
      slugTaken: 'Another kind has this name.',
      title: 'Add a kind',
    },
    begin: {
      text: 'Connect one in Plugins > Mail [Settings]. You can save the settings of members before.',
      title:
        'Members can only choose another password once a mail server is connected',
    },
    cancel: 'Cancel',
    checkFields: 'Could not save. Check the marked fields.',
    kinds: {
      actions: 'Actions',
      add: 'Add a kind',
      columns: {
        count: 'Members',
        isDefault: 'Default',
        name: 'Name',
        order: 'Order',
      },
      count: people,
      default: 'Default',
      defaultOf: (name: string) => `${name}: default`,
      delete: 'Delete',
      down: 'Move down',
      edit: 'Edit',
      failed: 'Could not save the kinds. Try again.',
      refused:
        'Could not save the kinds. Check that no two have the same name.',
      help: 'The list and the page of a member show the kind. With only one, they leave it out.',
      inUse: 'Could not save, as there are members of a kind that you deleted.',
      keep: {
        default: 'The default kind cannot be deleted',
        left: 'It can be deleted once the data of those who have left is deleted',
        members: (count: number) =>
          `Kinds with members cannot be deleted (${count.toLocaleString()})`,
      },
      menuOf: (name: string) => `Actions for ${name}`,
      most: `There can be ${MOST_KINDS} kinds`,
      title: 'Kinds of members',
      up: 'Move up',
    },
    list: {
      help: 'How administrators see the list of members.',
      mask: {
        help: 'Hides parts of names, emails, and phone numbers with *. The page of a member and Excel files show all of it. The activity log keeps when someone turns this off.',
        label: 'Hide names and contacts',
      },
      title: 'List of members',
    },
    lost: {
      others: 'Members with a password can still sign in.',
      text: 'The settings of the server have changed, or a backup came from another server, so the stored secrets cannot be read. Enter them again in [Settings] of each service.',
      title: (services: string[]) =>
        `Nobody can sign in with ${listedInEnglish(services)}. Enter the secret again`,
    },
    off: 'Off',
    on: 'On',
    password: {
      help: 'People join with a username and a password.',
      label: 'With a password',
      name: 'a password',
    },
    reset: {
      help: 'Page of your site where members choose another password. The link in the mail leads there.',
      inUse:
        'Keep the address, as there are members who sign in with a password.',
      label: 'Page for a new password',
      missing: 'Enter the address, so that people can join with a password.',
    },
    returnUrls: {
      empty: 'There is no address yet. Other services need at least one.',
      help: 'After they signed in at a service, members only come back to these addresses of your site. They are never sent anywhere else.',
      inUse:
        'Keep at least one address, as there are members who sign in with other services.',
      label: 'Return URL',
      missing:
        'Enter at least one address, so that people can use other services.',
      remove: 'Remove',
      removeOf: (url: string) => `Remove ${url}`,
      title: 'Return URLs',
      twice: 'This address is there already.',
    },
    services: {
      again: 'Enter again',
      callback: 'Callback address',
      callbackChanges: (before: string) =>
        `It was ${before} before. Once you save, enter the new address at the service as well.`,
      callbackInsecure:
        'Open the admin at its https:// address to save. The service sends people back there.',
      columns: {
        clientId: 'App key',
        name: 'Service',
        on: 'Use',
        secret: 'Secret',
      },
      copied: 'Copied the address.',
      copy: 'Copy the address',
      copyFailed: 'Could not copy. Select the address and copy it.',
      failed: 'Could not save. Try again.',
      help: 'Register an app of the customer at the service, and enter its keys here. The service only tells an ID, the email, and the name, or else the nickname.',
      needsKey: 'Enter the app key to turn it on',
      newSecret: 'Enter a new secret',
      received: 'What we get',
      save: 'Save',
      saved: 'Saved',
      savedBy: (day: string, name: string) => `Saved · ${day} ${name}`,
      savedOf: (name: string) => `Saved the keys of ${name}.`,
      secretFormat: 'Check that it is the whole secret.',
      secretHelp: 'It is not shown again after you save it.',
      secretKept:
        'For security, the stored secret is not shown. Enter a new one to change it.',
      secretLost: 'The stored secret cannot be used. Enter it again.',
      secretMissing: 'Enter the secret.',
      secretNew: 'New secret',
      secretPlaceholder: 'Secret',
      settings: 'Settings',
      settingsOf: (name: string) => `${name} settings`,
      title: 'Other services',
      tooLong: 'It is too long. Check what you copied.',
      wrongId: 'Leave out spaces.',
    },
    service: {
      apple: {
        callback: 'Enter this address in the Return URLs of the Services ID.',
        clientId: {
          help: 'Enter the Services ID that you made at Apple Developer > Identifiers.',
          label: 'Services ID',
        },
        received:
          'The name only comes when someone joins. Members can hide their email. To reach them, register the address of the sender at Apple Developer.',
        receivedItems: 'ID · Email · Name',
        secret: { label: 'Private key file (.p8)' },
      },
      google: {
        callback: 'Enter this address in the Authorized redirect URIs.',
        clientId: {
          help: 'Copy it from Google Cloud console > Credentials.',
          label: 'App key (Client ID)',
        },
        received: 'We only ask for openid, email, and profile.',
        receivedItems: 'ID · Email · Name',
        secret: { label: 'Secret (Client secret)' },
      },
      kakao: {
        callback: 'Enter this address in the Redirect URI at Kakao Developers.',
        clientId: {
          help: 'Copy it from Kakao Developers > App > Platform key > REST API key.',
          label: 'App key (REST API key)',
        },
        received:
          'Turn on the nickname and the email in the consent items of Kakao Login. Only apps with an additional permission can turn on the name.',
        receivedItems: 'ID · Email · Name (or else the nickname)',
        secret: { label: 'Secret (Client Secret)' },
      },
      naver: {
        callback: 'Enter this address in the Callback URL at Naver Developers.',
        clientId: {
          help: 'Copy it from Naver Developers > My Application > Overview.',
          label: 'App key (Client ID)',
        },
        received: 'Only turn on the name and the email in the provided items.',
        receivedItems: 'ID · Email · Name',
        secret: { label: 'Secret (Client Secret)' },
      },
    } satisfies Record<Service, ServiceWords>,
    apple: {
      choose: 'Choose the file',
      chooseNew: 'Choose another file',
      fileFormat: 'Check that it is the .p8 file from Apple.',
      fileHelp:
        'Apple lets you download it only once, so keep the file. It is not shown again after you save it.',
      fileMissing: 'Choose the file.',
      idFormat: 'It has 10 letters and digits.',
      keyId: { help: 'ID of the key that you made in Keys.', label: 'Key ID' },
      noFile: 'No file',
      teamId: {
        help: 'In your Membership details.',
        label: 'Team ID',
      },
    },
    missing: (label: string) => `Enter the ${label}.`,
    signUp: {
      help: 'How people join and sign in on your site. Turn on at least one, with a password or another service.',
      missing: 'Turn on at least one, with a password or another service.',
      missingNotice: 'Could not save. Turn on at least one way to join.',
      title: 'Ways to join',
    },
    title: 'Member settings',
    turnOff: {
      confirm: 'Turn off and save',
      text: (name: string, count: number, isService: boolean) =>
        `The ${people(count)} who ${count === 1 ? 'signs' : 'sign'} in with ${name} can still do so. Only ${isService ? 'joining with it and connecting it are' : 'joining with it is'} not possible anymore.`,
      title: (names: string[]) =>
        `Turn off joining with ${listedInEnglish(names)}?`,
    },
    urlFormat: 'Enter an address that begins with https://.',
    usernames: {
      begin: 'Choose now, as nobody can change it once there are members.',
      chosen: 'Members choose one',
      email: 'The email',
      label: 'Username',
      locked: (count: number) =>
        `Nobody can change it once there are members. (${count.toLocaleString()} now)`,
    },
  },
  ko: {
    add: '추가',
    addKind: {
      confirm: '추가',
      edit: '유형 수정',
      name: '이름',
      nameExample: '예: 교사',
      nameHelp:
        '관리자 화면에만 보입니다. 새로 가입한 회원은 늘 기본 유형이 됩니다.',
      nameMissing: '이름을 입력하세요.',
      nameTaken: '이미 있는 이름입니다.',
      save: '저장',
      slug: '공개 API 이름',
      slugExample: '예: teacher',
      slugFormat: '영문 소문자, 숫자, 하이픈(-)만 쓸 수 있습니다.',
      slugHelp:
        '고객사 사이트가 이 이름으로 유형을 구분합니다. 영문 소문자·숫자·하이픈(-)만 쓰고, 만든 뒤에는 바꿀 수 없습니다.',
      slugLocked:
        '고객사 사이트가 이 이름으로 유형을 구분하고 있어 바꿀 수 없습니다.',
      slugMissing: '공개 API 이름을 입력하세요.',
      slugTaken: '이미 쓰고 있는 이름입니다.',
      title: '유형 추가',
    },
    begin: {
      text: '플러그인 > 메일 [설정]에서 연결하세요. 회원 설정은 먼저 저장할 수 있습니다.',
      title: '메일 서버를 연결해야 회원이 비밀번호를 재설정할 수 있습니다',
    },
    cancel: '취소',
    checkFields: '저장하지 못했습니다. 표시된 칸을 확인하세요.',
    kinds: {
      actions: '할 일',
      add: '유형 추가',
      columns: {
        count: '회원 수',
        isDefault: '기본',
        name: '이름',
        order: '순서',
      },
      count: (count: number) => `${count.toLocaleString()}명`,
      default: '기본',
      defaultOf: (name: string) => `${name}: 기본`,
      delete: '삭제',
      down: '아래로 옮기기',
      edit: '수정',
      failed: '유형을 저장하지 못했습니다. 다시 시도해 주세요.',
      refused: '유형을 저장하지 못했습니다. 이름이 겹치지 않는지 확인하세요.',
      help: '회원 목록과 상세에 보이는 유형입니다. 유형이 1개뿐이면 회원 화면에서 유형 칸과 필터를 숨깁니다.',
      inUse: '지우려던 유형에 회원이 있어 저장하지 못했습니다.',
      keep: {
        default: '기본 유형은 지울 수 없습니다',
        left: '탈퇴한 회원의 정보가 남아 있어, 파기한 뒤에 지울 수 있습니다',
        members: (count: number) =>
          `회원이 있는 유형은 지울 수 없습니다 (${count.toLocaleString()}명)`,
      },
      menuOf: (name: string) => `${name} 관리`,
      most: `유형은 ${MOST_KINDS}개까지 만들 수 있습니다`,
      title: '회원 유형',
      up: '위로 옮기기',
    },
    list: {
      help: '관리자가 회원 목록을 볼 때의 설정입니다.',
      mask: {
        help: '이름, 이메일, 휴대폰의 일부를 *로 가립니다. 회원 상세와 엑셀에는 모두 나옵니다. 끄면 활동 기록에 남습니다.',
        label: '이름·연락처 가리기',
      },
      title: '회원 목록',
    },
    lost: {
      others: '아이디로 가입한 회원은 그대로 로그인합니다.',
      text: '서버 설정이 바뀌었거나 다른 서버에 백업을 복원해서 저장된 비밀 키를 쓸 수 없습니다. 간편 가입의 [설정]에서 업체마다 다시 넣으세요.',
      title: (services: string[]) =>
        `${toward(listed(services))} 로그인할 수 없습니다. 비밀 키를 다시 넣어 주세요`,
    },
    off: '사용 안 함',
    on: '사용',
    password: {
      help: '아이디와 비밀번호로 가입합니다.',
      label: '아이디 가입',
      name: '아이디',
    },
    reset: {
      help: '회원이 새 비밀번호를 정하는 고객사 사이트 화면의 주소입니다. 재설정 메일의 링크가 이 주소로 열립니다.',
      inUse: '아이디로 로그인하는 회원이 있어 주소를 비울 수 없습니다.',
      label: '비밀번호 재설정 화면',
      missing: '아이디 가입을 쓰려면 주소를 입력하세요.',
    },
    returnUrls: {
      empty: '등록한 주소가 없습니다. 간편 가입을 쓰려면 하나 이상 넣으세요.',
      help: '업체 로그인을 마친 회원은 여기 등록한 고객사 사이트 주소로만 돌아갑니다. 다른 주소로는 보내지 않습니다.',
      inUse:
        '간편 가입으로 로그인하는 회원이 있어 주소를 하나 이상 남겨야 합니다.',
      label: '돌아갈 주소',
      missing: '간편 가입을 쓰려면 주소를 하나 이상 넣으세요.',
      remove: '빼기',
      removeOf: (url: string) => `${url} 빼기`,
      title: '로그인 뒤 돌아갈 주소',
      twice: '이미 등록한 주소입니다.',
    },
    services: {
      again: '다시 넣어야 함',
      callback: '콜백 주소',
      callbackChanges: (before: string) =>
        `전에는 ${before}였습니다. 저장한 뒤 업체 사이트에도 새 주소를 넣으세요.`,
      callbackInsecure:
        '업체가 회원을 이 주소로 돌려보냅니다. 관리자 화면을 https:// 주소로 열고 저장하세요.',
      columns: {
        clientId: '앱 키',
        name: '업체',
        on: '사용',
        secret: '비밀 키',
      },
      copied: '주소를 복사했습니다.',
      copy: '주소 복사',
      copyFailed: '복사하지 못했습니다. 주소를 선택해 직접 복사하세요.',
      failed: '저장하지 못했습니다. 다시 시도해 주세요.',
      help: '업체 개발자 사이트에 고객사 명의로 앱을 등록하고 받은 키를 넣으세요. 업체에서는 고유 번호·이메일·이름(없으면 닉네임)만 받습니다.',
      needsKey: '앱 키를 넣어야 켤 수 있습니다',
      newSecret: '새 비밀 키 넣기',
      received: '받는 정보',
      save: '저장',
      saved: '저장됨',
      savedBy: (day: string, name: string) => `저장됨 · ${day} ${name}`,
      savedOf: (name: string) => `${name} 키를 저장했습니다.`,
      secretFormat: '비밀 키 전체를 넣었는지 확인하세요.',
      secretHelp: '저장한 뒤에는 다시 보여 주지 않습니다.',
      secretKept:
        '보안을 위해 저장한 비밀 키는 다시 보여 주지 않습니다. 바꾸려면 새 키를 넣으세요.',
      secretLost: '저장된 비밀 키를 쓸 수 없습니다. 다시 넣으세요.',
      secretMissing: '비밀 키를 입력하세요.',
      secretNew: '새 비밀 키',
      secretPlaceholder: '비밀 키',
      settings: '설정',
      settingsOf: (name: string) => `${name} 설정`,
      title: '간편 가입',
      tooLong: '너무 깁니다. 복사한 내용을 확인하세요.',
      wrongId: '빈칸 없이 넣으세요.',
    },
    service: {
      apple: {
        callback: 'Services ID의 Return URLs에 이 주소를 넣으세요.',
        clientId: {
          help: 'Apple 개발자 사이트 > Identifiers에서 만든 Services ID를 넣으세요.',
          label: 'Services ID',
        },
        received:
          '이름은 처음 가입할 때만 옵니다. 회원이 이메일을 가릴 수 있어, 그런 회원에게 메일을 보내려면 보내는 주소를 Apple 개발자 사이트에 등록해야 합니다.',
        receivedItems: '고유 번호 · 이메일 · 이름',
        secret: { label: '비밀 키 파일 (.p8)' },
      },
      google: {
        callback: '승인된 리디렉션 URI에 이 주소를 넣으세요.',
        clientId: {
          help: 'Google Cloud 콘솔 > 사용자 인증 정보에서 복사해 넣으세요.',
          label: '앱 키 (클라이언트 ID)',
        },
        received: 'openid, email, profile만 요청합니다.',
        receivedItems: '고유 번호 · 이메일 · 이름',
        secret: { label: '비밀 키 (클라이언트 보안 비밀번호)' },
      },
      kakao: {
        callback: '카카오 개발자 사이트의 리다이렉트 URI에 이 주소를 넣으세요.',
        clientId: {
          help: '카카오 개발자 사이트 > 앱 > 플랫폼 키 > REST API 키에서 복사해 넣으세요.',
          label: '앱 키 (REST API 키)',
        },
        received:
          '카카오 로그인 동의 항목에서 닉네임과 이메일을 켜세요. 이름은 추가 권한을 받은 앱만 켤 수 있습니다.',
        receivedItems: '고유 번호 · 이메일 · 이름(없으면 닉네임)',
        secret: { label: '비밀 키 (클라이언트 시크릿)' },
      },
      naver: {
        callback: '네이버 개발자 센터의 Callback URL에 이 주소를 넣으세요.',
        clientId: {
          help: '네이버 개발자 센터 > 내 애플리케이션 > 개요에서 복사해 넣으세요.',
          label: '앱 키 (Client ID)',
        },
        received: '제공 정보에서 이름과 이메일만 켜세요.',
        receivedItems: '고유 번호 · 이메일 · 이름',
        secret: { label: '비밀 키 (Client Secret)' },
      },
    },
    apple: {
      choose: '파일 고르기',
      chooseNew: '새 파일 고르기',
      fileFormat: 'Apple에서 받은 .p8 파일이 맞는지 확인하세요.',
      fileHelp:
        'Apple에서 한 번만 내려받을 수 있으니 파일을 따로 보관하세요. 저장한 뒤에는 다시 보여 주지 않습니다.',
      fileMissing: '비밀 키 파일을 고르세요.',
      idFormat: '영문과 숫자 10자입니다.',
      keyId: { help: 'Keys에서 만든 키의 ID입니다.', label: 'Key ID' },
      noFile: '고른 파일 없음',
      teamId: {
        help: '개발자 계정의 Membership details에 있습니다.',
        label: 'Team ID',
      },
    },
    missing: (label: string) =>
      label.startsWith('앱 키')
        ? '앱 키를 입력하세요.'
        : `${label}를 입력하세요.`,
    signUp: {
      help: '회원이 고객사 사이트에서 가입하고 로그인하는 방법입니다. 아이디 가입과 간편 가입 중 하나 이상을 켜야 저장할 수 있습니다.',
      missing:
        '아이디 가입과 간편 가입 중 하나 이상을 켜야 저장할 수 있습니다.',
      missingNotice: '저장하지 못했습니다. 가입 방식을 하나 이상 켜세요.',
      title: '가입 방식',
    },
    title: '회원 설정',
    turnOff: {
      confirm: '끄고 저장',
      text: (name: string, count: number, isService: boolean) =>
        `${toward(name)} 로그인하는 회원 ${count.toLocaleString()}명은 지금처럼 로그인할 수 있습니다. 새로 ${toward(name)} 가입하${isService ? '거나 연결하' : ''}는 것만 막습니다.`,
      title: (names: string[]) => `${names.join(', ')} 가입을 끌까요?`,
    },
    urlFormat: 'https://로 시작하는 주소를 넣으세요.',
    usernames: {
      begin: '회원이 생기면 바꿀 수 없으니 먼저 정하세요.',
      chosen: '아이디 직접 입력',
      email: '이메일을 아이디로',
      label: '아이디 형식',
      locked: (count: number) =>
        `회원이 1명이라도 있으면 바꿀 수 없습니다. (지금 회원 ${count.toLocaleString()}명)`,
    },
  },
}

export type SettingsText = (typeof TEXT)['ko']

export const settingsText = (locale: Locale): SettingsText => TEXT[locale]
