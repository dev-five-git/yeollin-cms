import { languageName } from '@/lib/content-edit'
import type { Locale } from '@/lib/locale'
import { retentionName } from '@/lib/retention'

const TEXT = {
  en: {
    consent: {
      details: 'Details',
      detailsHelp:
        'Write why the data is collected, which, for how long, that people can refuse, and what happens then.',
      detailsMissing: 'Enter the details.',
      endless: {
        chosen:
          'They stay after they are done. Choose a period in Personal data disposal, or write into the details below when you delete them yourself.',
        own: 'They stay after they are done. Write into the details below when you delete them yourself.',
        title: 'Nobody has chosen how long inquiries stay',
      },
      help: 'Visitors have to agree to this before they send an inquiry. Write it in every language.',
      label: 'Consent',
      labelMissing: 'Enter the consent.',
      languages: 'Languages of the consent',
      period: (months: number, chosen: boolean) =>
        `The period has to be ${chosen ? 'the one in Personal data disposal' : 'the one after which they are deleted'} (${retentionName(months, 'en')} from the day they are done).`,
      title: 'Privacy consent',
      /** What visitors see until the language has both texts. */
      until: (language: string, isFirst: boolean, isBegun: boolean) => {
        const name = languageName(language, 'en')
        const text = `the ${isFirst ? 'first text' : 'text'} in ${name}`
        return isBegun
          ? `Visitors see this once both fields are filled in. Until then, they see ${text}.`
          : `While it is empty, this language shows ${text}.`
      },
    },
    notify: {
      format: (address: string) =>
        `Check the format of the email address. '${address}'`,
      help: 'They get a mail for every new inquiry. Write one address in each line, or none to send no mails. What people ask is not in the mail.',
      label: 'Addresses to notify',
      needsPassword: {
        text: 'Enter the password again in Plugins > Mails [Settings]. You can write the addresses before.',
        title: 'No mails can be sent now',
      },
      notSetUp: {
        text: 'Connect one in Plugins > Mails [Settings]. You can write the addresses before.',
        title:
          'Notifications and answers are only sent once a mail server is connected',
      },
      title: 'New inquiries',
      tooMany: 'There can be up to 10 addresses.',
    },
    refused: 'Could not save. Check the marked fields.',
    saveFailed: 'Could not save. Try again.',
    title: 'Inquiry settings',
  },
  ko: {
    consent: {
      details: '자세한 내용',
      detailsHelp:
        '수집 목적, 항목, 보유 기간, 거부할 권리와 불이익을 모두 적으세요.',
      detailsMissing: '자세한 내용을 입력하세요.',
      endless: {
        chosen:
          '처리를 마쳐도 지워지지 않고 계속 남습니다. 개인정보 파기에서 기간을 정하거나, 직접 지울 때를 아래 자세한 내용에 적으세요.',
        own: '처리를 마쳐도 지워지지 않고 계속 남습니다. 직접 지울 때를 아래 자세한 내용에 적으세요.',
        title: '문의의 보관 기간을 정하지 않았습니다',
      },
      help: '문의를 보내기 전에 방문자가 꼭 동의해야 하는 내용입니다. 언어마다 씁니다.',
      label: '동의 문구',
      labelMissing: '동의 문구를 입력하세요.',
      languages: '동의 문구의 언어',
      period: (months: number, chosen: boolean) =>
        `보유 기간은 ${chosen ? '개인정보 파기에서 정한 기간' : '문의를 파기하는 기간'}(처리를 마친 날부터 ${retentionName(months, 'ko')})과 같아야 합니다.`,
      title: '개인정보 동의',
      until: (language: string, isFirst: boolean, isBegun: boolean) => {
        const name = languageName(language, 'ko')
        const text = isFirst ? `${name}로 된 처음 문구를` : `${name} 문구를`
        return isBegun
          ? `두 칸을 모두 써야 방문자에게 보입니다. 그전에는 ${text} 보여 줍니다.`
          : `비워 두면 이 언어에서${isFirst ? '는' : '도'} ${text} 보여 줍니다.`
      },
    },
    notify: {
      format: (address: string) =>
        `이메일 주소 형식이 맞는지 확인하세요. '${address}'`,
      help: '새 문의가 들어오면 메일로 알립니다. 한 줄에 하나씩 쓰고, 비우면 보내지 않습니다. 문의 내용은 메일에 넣지 않습니다.',
      label: '알림 받을 주소',
      needsPassword: {
        text: '플러그인 > 메일 [설정]에서 비밀번호를 다시 넣어 주세요. 주소는 미리 적어 둘 수 있습니다.',
        title: '지금 메일을 보낼 수 없습니다',
      },
      notSetUp: {
        text: '플러그인 > 메일 [설정]에서 연결하세요. 주소는 미리 적어 둘 수 있습니다.',
        title: '메일 서버를 연결해야 알림과 답변 메일이 나갑니다',
      },
      title: '새 문의 알림',
      tooMany: '주소는 10개까지 넣을 수 있습니다.',
    },
    refused: '저장하지 못했습니다. 표시된 칸을 확인하세요.',
    saveFailed: '저장하지 못했습니다. 다시 시도해 주세요.',
    title: '문의 설정',
  },
}

export type SettingsText = (typeof TEXT)['ko']
export const settingsText = (locale: Locale): SettingsText => TEXT[locale]
