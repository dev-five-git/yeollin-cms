import type { Locale } from '@/lib/locale'

/** By the names that the server gives them. */
type Failures = Record<
  string,
  {
    /** Whether the number of attempts says something about it. */
    attempted?: boolean
    /** In the history. */
    long: string
    /** After the result in the list, where there is less room. */
    short: string
  }
>

const TEXT = {
  en: {
    actions: 'Actions',
    add: 'Add webhook',
    added: 'The webhook was added.',
    allEvents: 'All',
    attempts: (count: number) =>
      count === 1 ? '1 attempt' : `${count} attempts`,
    cancel: 'Cancel',
    columns: {
      event: 'Event',
      events: 'Events',
      latest: 'Latest delivery',
      name: 'Webhook',
      note: 'Details',
      result: 'Result',
      time: 'Time',
      use: 'Use',
    },
    delete: 'Delete',
    deleteEffect: (count: number) =>
      count > 0
        ? `Nothing is sent to this address any more, and its ${count} deliveries are deleted from the history.`
        : 'Nothing is sent to this address any more.',
    deleteFailed: 'Could not delete the webhook. Try again.',
    deleteTitle: 'Delete the webhook?',
    deleted: 'The webhook was deleted.',
    dialog: {
      add: 'Add',
      address: 'Address',
      addressFailed: 'Could not load the address.',
      allowPrivate: 'Allow addresses in the private network of the server',
      copied: 'The secret was copied.',
      copy: 'Copy the secret',
      copyFailed: 'Could not copy. Select and copy it yourself.',
      edit: 'Edit webhook',
      events: 'Events to send',
      generate: 'Generate',
      hideSecret: 'Hide the secret',
      name: 'Name',
      retry: 'Try again',
      save: 'Save',
      secret: 'Signing secret',
      secretHelp:
        'The receiver uses it to check that a request is genuine. At least 32 characters. Nobody can read it again once it is saved.',
      secretKept: 'Leave empty to keep the one it has',
      seconds: 'seconds (1–30)',
      showSecret: 'Show the secret',
      timeout: 'Time limit',
    },
    edit: 'Edit',
    empty: 'There are no webhooks yet',
    errors: {
      ADDRESS_HAS_EXTRAS:
        'The address cannot have a #, a username, or a password.',
      ADDRESS_INVALID: 'Enter an address that starts with http:// or https://.',
      EVENTS_REQUIRED: 'Choose at least one event.',
      NAME_INVALID: 'Enter a name.',
      NAME_TAKEN: 'Another webhook has this name.',
      PRIVATE_ADDRESS: 'Allow it below to send to a private network.',
      SECRET_INVALID: 'Enter at least 32 characters, or generate one.',
      TIMEOUT_INVALID: 'Enter a number from 1 to 30.',
    },
    failures: {
      event_removed: {
        long: 'Stopped, the event was removed',
        short: 'stopped',
      },
      failed: { attempted: true, long: 'Not sent', short: '' },
      interrupted: { long: 'Stopped while sending', short: 'stopped' },
      not_sent: { long: 'No longer sent', short: '' },
      private_address: {
        long: 'Not sent to a private network',
        short: 'private network',
      },
      secret_unreadable: {
        long: 'Stopped, enter the signing secret again',
        short: 'stopped',
      },
      status: { attempted: true, long: 'Receiver error {status}', short: '' },
      timeout: { attempted: true, long: 'Timed out', short: 'timed out' },
      turned_off: {
        long: 'Stopped, the webhook was turned off',
        short: 'stopped',
      },
      unknown_host: {
        attempted: true,
        long: 'Server not found',
        short: 'no server',
      },
      unreachable: {
        attempted: true,
        long: 'No connection',
        short: 'no connection',
      },
    } as Failures,
    gone: 'Another administrator has already deleted this webhook.',
    history: {
      all: 'All results',
      empty: 'Nothing has been sent yet',
      failed: 'Could not load the history',
      of: (name: string) => `Webhook: ${name}`,
      result: 'Result',
      title: 'Deliveries',
      webhook: 'Webhook',
    },
    menuOf: (name: string) => `Actions for ${name}`,
    more: (count: number) => `${count} more`,
    noEvents: 'No events chosen',
    off: 'Off',
    oldEvent: 'Earlier event',
    on: 'On',
    results: { dead_letter: 'Failed', delivered: 'Sent', pending: 'Sending' },
    retrying: (attempt: number) => `Trying again · attempt ${attempt}`,
    saveFailed: 'Could not save. Try again.',
    saved: 'Saved.',
    sendAgain: 'Send again',
    sendAgainFailed: 'Could not send it again. Try again.',
    sendGone: 'What it would send is no longer there.',
    sendNotChosen: 'Choose this event to send it again.',
    sendOff: 'Turn the webhook on to send it again.',
    show: (name: string) => `Show the deliveries of ${name}`,
    title: 'Webhooks',
    undone: 'This cannot be undone.',
    useOf: (name: string) => `Use ${name}`,
  },
  ko: {
    actions: '작업',
    add: '웹훅 추가',
    added: '웹훅을 추가했습니다.',
    allEvents: '모두',
    attempts: (count: number) => `${count}번 시도`,
    cancel: '취소',
    columns: {
      event: '이벤트',
      events: '이벤트',
      latest: '최근 전송',
      name: '웹훅',
      note: '내용',
      result: '결과',
      time: '일시',
      use: '사용',
    },
    delete: '삭제',
    deleteEffect: (count: number) =>
      count > 0
        ? `이 주소로 더 이상 알리지 않고, 전송 이력 ${count.toLocaleString()}건도 함께 삭제됩니다.`
        : '이 주소로 더 이상 알리지 않습니다.',
    deleteFailed: '웹훅을 삭제하지 못했습니다. 다시 시도해 주세요.',
    deleteTitle: '웹훅을 삭제할까요?',
    deleted: '웹훅을 삭제했습니다.',
    dialog: {
      add: '추가',
      address: '받는 주소',
      addressFailed: '주소를 불러오지 못했습니다.',
      allowPrivate: '서버와 같은 내부망 주소로 보내기 허용',
      copied: '서명 비밀값을 복사했습니다.',
      copy: '서명 비밀값 복사',
      copyFailed: '복사하지 못했습니다. 직접 선택해 복사하세요.',
      edit: '웹훅 수정',
      events: '보낼 이벤트',
      generate: '만들기',
      hideSecret: '서명 비밀값 숨기기',
      name: '이름',
      retry: '다시 시도',
      save: '저장',
      secret: '서명 비밀값',
      secretHelp:
        '받는 쪽에서 요청이 맞는지 확인할 때 씁니다. 32자 이상. 저장하면 다시 볼 수 없습니다.',
      secretKept: '비워 두면 지금 값을 그대로 씁니다',
      seconds: '초 (1~30)',
      showSecret: '서명 비밀값 보기',
      timeout: '제한 시간',
    },
    edit: '수정',
    empty: '아직 만든 웹훅이 없습니다',
    errors: {
      ADDRESS_HAS_EXTRAS: '주소에 #, 아이디, 비밀번호는 넣을 수 없습니다.',
      ADDRESS_INVALID: 'http://나 https://로 시작하는 주소를 입력하세요.',
      EVENTS_REQUIRED: '보낼 이벤트를 하나 이상 고르세요.',
      NAME_INVALID: '이름을 입력하세요.',
      NAME_TAKEN: '이미 쓰고 있는 웹훅 이름입니다. 다른 이름을 입력하세요.',
      PRIVATE_ADDRESS: '내부망 주소로 보내려면 아래에서 허용하세요.',
      SECRET_INVALID: '32자 이상 입력하거나 [만들기]를 누르세요.',
      TIMEOUT_INVALID: '1부터 30까지의 숫자를 입력하세요.',
    },
    failures: {
      event_removed: { long: '이벤트를 빼서 멈춤', short: '멈춤' },
      failed: { attempted: true, long: '보내지 못함', short: '' },
      interrupted: { long: '보내는 중에 멈춤', short: '멈춤' },
      not_sent: { long: '더 이상 보내지 않음', short: '' },
      private_address: {
        long: '내부망 주소라 보내지 않음',
        short: '내부망 주소',
      },
      secret_unreadable: {
        long: '서명 비밀값을 다시 넣어야 해서 멈춤',
        short: '멈춤',
      },
      status: { attempted: true, long: '받는 쪽 오류 {status}', short: '' },
      timeout: { attempted: true, long: '시간 초과', short: '시간 초과' },
      turned_off: { long: '웹훅을 꺼서 멈춤', short: '멈춤' },
      unknown_host: {
        attempted: true,
        long: '서버를 찾을 수 없음',
        short: '서버 없음',
      },
      unreachable: { attempted: true, long: '연결 실패', short: '연결 실패' },
    } as Failures,
    gone: '다른 관리자가 먼저 삭제한 웹훅입니다.',
    history: {
      all: '결과 전체',
      empty: '아직 보낸 기록이 없습니다',
      failed: '전송 이력을 불러오지 못했습니다',
      of: (name: string) => `웹훅: ${name}`,
      result: '결과',
      title: '전송 이력',
      webhook: '웹훅',
    },
    menuOf: (name: string) => `${name} 작업`,
    more: (count: number) => `외 ${count}개`,
    noEvents: '고른 이벤트 없음',
    off: '사용 안 함',
    oldEvent: '예전 이벤트',
    on: '사용',
    results: { dead_letter: '실패', delivered: '성공', pending: '보내는 중' },
    retrying: (attempt: number) => `다시 시도하는 중 · ${attempt}번째`,
    saveFailed: '저장하지 못했습니다. 다시 시도해 주세요.',
    saved: '저장했습니다.',
    sendAgain: '다시 보내기',
    sendAgainFailed: '다시 보내지 못했습니다. 다시 시도해 주세요.',
    sendGone: '보낼 내용이 남아 있지 않아 다시 보낼 수 없습니다.',
    sendNotChosen: '이 이벤트를 고른 뒤 다시 보내세요.',
    sendOff: '웹훅을 켠 뒤 다시 보내세요.',
    show: (name: string) => `${name} 전송 이력 보기`,
    title: '웹훅',
    undone: '삭제하면 되돌릴 수 없습니다.',
    useOf: (name: string) => `${name} 사용`,
  },
}

export type WebhooksText = (typeof TEXT)['ko']

export const webhooksText = (locale: Locale): WebhooksText => TEXT[locale]
