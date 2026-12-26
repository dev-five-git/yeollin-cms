import type { Consent } from './settings-api'

/** What visitors agree to until someone writes another text, as `plugins/inquiries/src/settings.rs` has it. */
export function firstConsent(locale: string, months: number | null): Consent {
  const years = months && months % 12 === 0 ? months / 12 : null
  if (locale.startsWith('ko')) {
    const kept = months
      ? `처리를 마친 날부터 ${years ? `${years}년` : `${months}개월`}`
      : '삭제할 때까지'
    return {
      details: `수집 목적: 문의 확인과 답변\n수집 항목: 이름, 이메일, 문의 내용, 첨부 파일\n보유 기간: ${kept}\n동의하지 않을 수 있으며, 동의하지 않으면 문의를 보낼 수 없습니다.`,
      label: '개인정보 수집·이용에 동의합니다.',
    }
  }
  const count = years ?? months
  const unit = `${years ? 'year' : 'month'}${count === 1 ? '' : 's'}`
  const kept = count
    ? `for ${count} ${unit} from the day the inquiry is closed`
    : 'until we delete it'
  return {
    details: `Purpose: to read and answer your inquiry\nData: name, email, inquiry, and attached files\nKept: ${kept}\nYou may refuse, but then you cannot send an inquiry.`,
    label: 'I agree to the collection and use of my personal information.',
  }
}
