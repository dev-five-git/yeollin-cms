import type { Locale } from '@/lib/locale'

import type { Security } from './api'
import type { Problem } from './mail-draft'

/** The particle after an address, by how its end is read. */
const toward = (address: string) =>
  /([mn]|net)$/i.test(address) ? `${address}으로` : `${address}로`

const TEXT = {
  en: {
    again: {
      text: 'The stored password is not used for another server address or username.',
      title: 'Enter the password again',
    },
    back: 'Back to mails',
    errors: {
      ADDRESS_FORMAT: 'Check the format of the email address.',
      ADDRESS_MISSING: 'Enter the address of the sender.',
      ADMIN_EXTRAS:
        'The address cannot have a ?, a #, a username, or a password.',
      ADMIN_FORMAT: 'Enter an address that starts with http:// or https://.',
      ADMIN_MISSING: 'Enter the address of the admin.',
      HOST_MISSING: 'Enter the address of the server.',
      PASSWORD_AGAIN:
        'Enter the password. It is needed again after changing the server address or username.',
      PASSWORD_LOST: 'The stored password cannot be used. Enter it again.',
      PASSWORD_MISSING: 'Enter the password.',
      PORT: 'Enter a number from 1 to 65535.',
      REPLY_FORMAT: 'Check the format of the email address.',
    } satisfies Record<Problem, string>,
    example: (value: string) => `Such as ${value}`,
    fields: {
      adminUrl: {
        filled: 'The address that you have open now is filled in.',
        help: 'People who get mails must be able to open it. Links in mails, such as [View response], lead there.',
        label: 'Admin address',
      },
      fromAddress: {
        help: 'The server below must be allowed to send for this address.',
        label: 'Sender address',
      },
      fromName: {
        help: 'The name that people see. Leave it empty to use the name of the site.',
        label: 'Sender name',
      },
      host: { label: 'Server address' },
      password: {
        kept: 'Saved',
        keptHelp:
          'A saved password is not shown again. Only enter one to change it.',
        label: 'Password',
        newHelp: 'It is not shown again after saving.',
        ofNewServer: 'Password of the new server',
      },
      port: { label: 'Port' },
      replyTo: {
        help: 'Leave it empty to get answers at the sender address.',
        label: 'Reply address',
      },
      security: {
        help: 'Choosing one fills in the port that it mostly uses.',
        label: 'Encryption',
      },
      username: {
        help: 'Leave it empty to connect without a username and password.',
        label: 'Username',
      },
    },
    lost: {
      placeholder: 'Password of the mail server',
      text: 'The stored password cannot be used, because the settings of the server have changed or a backup was restored on another one. Mails that failed in the meantime can be sent again from the history once you have saved the password.',
      title: 'Mails are not being sent. Enter the password again',
    },
    notSetUp: {
      text: 'Connect a mail server to send mails, such as those about new responses.',
      title: 'Mails cannot be sent yet',
    },
    open: {
      text: 'Only use this for a mail server inside of your organization.',
      title: 'Mail contents are sent without encryption',
      withPassword:
        'The password and mail contents are sent without encryption',
    },
    saveFailed: 'Could not save. Try again shortly.',
    security: {
      none: 'None',
      startTls: 'STARTTLS',
      tls: 'SSL/TLS',
    } satisfies Record<Security, string>,
    sender: 'Used in every mail',
    server: 'Mail server',
    serverHelp: 'Enter what your mail server or service tells you about SMTP.',
    test: {
      cancel: 'Cancel',
      failed: 'Could not send the test mail',
      help: 'It is sent with the settings on this page, also before you save them.',
      invalid: 'Check the format of the email address.',
      missing: 'Enter an address.',
      reasons: {
        failed: 'The test mail could not be sent. Try again shortly.',
        login:
          'The mail server does not accept the username or password. Correct them and send it again.',
        noAnswer: 'The mail server did not answer in time. Try again shortly.',
        refused: 'The mail server refused the address of the recipient.',
        sender: 'The mail server does not allow this sender address.',
        unknownHost: 'There is no such mail server. Check the server address.',
        unreachable:
          'Could not connect to the mail server. Check the port and the encryption.',
      },
      reply: (reply: string) => ` (Answer of the server: ${reply})`,
      send: 'Send',
      sent: (to: string) => `A test mail was sent to ${to}. Check its inbox.`,
      title: 'Send a test mail',
      to: 'Recipient',
    },
    title: 'Mail settings',
  },
  ko: {
    again: {
      text: '서버 주소나 아이디를 바꾸면 저장된 비밀번호를 쓰지 않습니다.',
      title: '비밀번호를 다시 넣어 주세요',
    },
    back: '발송으로 돌아가기',
    errors: {
      ADDRESS_FORMAT: '이메일 주소 형식이 맞는지 확인하세요.',
      ADDRESS_MISSING: '보내는 주소를 입력하세요.',
      ADMIN_EXTRAS: '주소에 ?, #, 아이디, 비밀번호는 넣을 수 없습니다.',
      ADMIN_FORMAT: 'http://나 https://로 시작하는 주소를 입력하세요.',
      ADMIN_MISSING: '관리자 화면 주소를 입력하세요.',
      HOST_MISSING: '서버 주소를 입력하세요.',
      PASSWORD_AGAIN:
        '비밀번호를 입력하세요. 서버 주소나 아이디를 바꾸면 다시 넣어야 합니다.',
      PASSWORD_LOST: '저장된 비밀번호를 쓸 수 없습니다. 다시 넣어 주세요.',
      PASSWORD_MISSING: '비밀번호를 입력하세요.',
      PORT: '1부터 65535까지의 숫자를 입력하세요.',
      REPLY_FORMAT: '이메일 주소 형식이 맞는지 확인하세요.',
    },
    example: (value: string) => `예: ${value}`,
    fields: {
      adminUrl: {
        filled: '지금 열어 둔 주소를 채워 두었습니다.',
        help: '메일을 받는 사람이 열 수 있는 주소여야 합니다. 메일 속 [응답 보기] 같은 링크에 씁니다.',
        label: '관리자 화면 주소',
      },
      fromAddress: {
        help: '아래 메일 서버에서 보낼 수 있는 주소여야 합니다.',
        label: '보내는 주소',
      },
      fromName: {
        help: '받는 사람에게 보이는 이름입니다. 비우면 사이트 이름으로 보냅니다.',
        label: '보내는 이름',
      },
      host: { label: '서버 주소' },
      password: {
        kept: '저장되어 있습니다',
        keptHelp:
          '저장한 비밀번호는 다시 보여 주지 않습니다. 바꿀 때만 새로 쓰세요.',
        label: '비밀번호',
        newHelp: '저장한 뒤에는 다시 보여 주지 않습니다.',
        ofNewServer: '새 서버의 비밀번호',
      },
      port: { label: '포트' },
      replyTo: {
        help: '비우면 보내는 주소로 답장이 옵니다.',
        label: '답장 받을 주소',
      },
      security: {
        help: '고르면 그 방식에서 많이 쓰는 포트를 채웁니다.',
        label: '보안 연결',
      },
      username: {
        help: '비우면 아이디와 비밀번호 없이 연결합니다.',
        label: '아이디',
      },
    },
    lost: {
      placeholder: '메일 서버의 비밀번호',
      text: '서버 설정이 바뀌었거나 다른 서버에 백업을 복원해서 저장된 비밀번호를 쓸 수 없습니다. 그동안 실패한 메일은 비밀번호를 저장한 뒤 발송 이력에서 다시 보낼 수 있습니다.',
      title: '메일이 나가지 않고 있습니다. 비밀번호를 다시 넣어 주세요',
    },
    notSetUp: {
      text: '메일 서버를 연결하면 폼 접수 알림 같은 메일이 나갑니다.',
      title: '아직 메일을 보낼 수 없습니다',
    },
    open: {
      text: '회사나 기관 안의 메일 서버에 연결할 때만 쓰세요.',
      title: '메일 내용이 암호화되지 않은 채 나갑니다',
      withPassword: '비밀번호와 메일 내용이 암호화되지 않은 채 나갑니다',
    },
    saveFailed: '저장하지 못했습니다. 잠시 뒤에 다시 시도하세요.',
    security: { none: '사용 안 함', startTls: 'STARTTLS', tls: 'SSL/TLS' },
    sender: '모든 메일에 쓰는 정보',
    server: '메일 서버',
    serverHelp: '쓰는 메일 서버나 발송 서비스가 알려 준 SMTP 정보를 넣으세요.',
    test: {
      cancel: '취소',
      failed: '테스트 메일을 보내지 못했습니다',
      help: '지금 화면에 쓴 설정으로 보냅니다. 저장하기 전에 눌러도 됩니다.',
      invalid: '이메일 주소 형식이 맞는지 확인하세요.',
      missing: '받을 주소를 입력하세요.',
      reasons: {
        failed: '테스트 메일을 보내지 못했습니다. 잠시 뒤에 다시 보내세요.',
        login:
          '메일 서버가 아이디나 비밀번호를 받아들이지 않았습니다. 고친 뒤 다시 보내세요.',
        noAnswer: '메일 서버가 답하지 않았습니다. 잠시 뒤에 다시 보내세요.',
        refused: '메일 서버가 받을 주소를 거절했습니다.',
        sender: '메일 서버가 이 보내는 주소를 허용하지 않습니다.',
        unknownHost: '메일 서버를 찾을 수 없습니다. 서버 주소를 확인하세요.',
        unreachable:
          '메일 서버에 연결하지 못했습니다. 포트와 보안 연결을 확인하세요.',
      },
      reply: (reply: string) => ` (서버가 보낸 답: ${reply})`,
      send: '보내기',
      sent: (to: string) =>
        `${toward(to)} 테스트 메일을 보냈습니다. 받은편지함을 확인하세요.`,
      title: '테스트 메일 보내기',
      to: '받을 주소',
    },
    title: '메일 설정',
  },
}

export type SettingsText = (typeof TEXT)['ko']

export const settingsText = (locale: Locale): SettingsText => TEXT[locale]
