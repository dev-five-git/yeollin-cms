import type { Locale } from '@/lib/locale'

import type { WidgetKind } from './api'
import type { Bar, Grouping } from './bars'

/** The Korean particle that fits a name. Other scripts get both forms. */
const particle = (name: string, closed: string, open: string) => {
  const code = name.charCodeAt(name.length - 1) - 0xac00
  if (code < 0 || code > 11_171) return `${closed}(${open})`
  return code % 28 ? closed : open
}
const topic = (name: string) => particle(name, '은', '는')
const object = (name: string) => particle(name, '을', '를')

const quoted = (names: string[]) => names.map((name) => `‘${name}’`).join(', ')

const ko = {
  all: '전체보기',
  back: '대시보드로 돌아가기',
  chart: {
    bar: (period: string, count: string) => `${period}: ${count}`,
    empty: '아직 데이터가 없습니다',
    first: (days: number) => `첫 막대는 ${days}일치`,
    last: (days: number) => `마지막 막대는 ${days}일치`,
    sentence: (note: string) => `${note}입니다`,
    total: (days: number, count: string) => `최근 ${days}일 · ${count}`,
  },
  detail: {
    average: '하루 평균',
    busiest: '가장 많은 날',
    byPart: (kind: string) => `${kind}별`,
    chart: '그래프',
    custom: '직접 고르기',
    days: (count: number) => `${count}일`,
    download: '엑셀 내려받기',
    downloadFailed: '파일을 만들지 못했습니다. 다시 시도해 주세요.',
    fewer: (count: string) => `지난 기간보다 ${count} 줄었습니다`,
    more: (count: string) => `지난 기간보다 ${count} 늘었습니다`,
    menu: '더 보기',
    period: '기간',
    previous: (count: string) => `지난 기간 ${count}`,
    same: '지난 기간과 같습니다',
    split: '나누어 보기',
    table: '표',
    title: '위젯 자세히',
    total: '합계',
    totalOfPeriod: '기간 합계',
    view: '보는 방법',
  },
  edit: '편집',
  failed: '불러오지 못했습니다',
  groupings: {
    day: { column: '날짜', title: (subject: string) => `일별 ${subject}` },
    month: { column: '월', title: (subject: string) => `월별 ${subject}` },
    week: { column: '주', title: (subject: string) => `주별 ${subject}` },
  } satisfies Record<Grouping, unknown>,
  more: '자세히',
  kinds: {
    chart: '그래프',
    number: '숫자',
    shortcuts: '바로가기',
  } satisfies Record<WidgetKind, string>,
  none: '대시보드에 보여 줄 위젯이 없습니다',
  outside: '새 창에서 열림',
  retry: '다시 시도',
  settings: '대시보드 설정',
  setup: {
    actions: '관리',
    address: '주소',
    addressError:
      '관리자 화면 주소는 /로, 바깥 주소는 https://로 시작해야 합니다.',
    addressHelp:
      '관리자 화면 안의 주소는 /로 시작합니다. 바깥 주소는 https만 넣을 수 있고 새 창으로 열립니다.',
    add: '추가',
    addTitle: '바로가기 추가',
    apply: '수정',
    cancel: '취소',
    change: '수정',
    changeTitle: '바로가기 수정',
    down: '아래로 옮기기',
    empty: '아직 추가한 바로가기가 없습니다',
    failed: '저장하지 못했습니다. 다시 시도해 주세요.',
    hidden: '사용 안 함',
    kept: (kind: string) => `${kind}${particle(kind, '과', '와')} 함께`,
    kind: '종류',
    moved: (name: string, place: number) =>
      `${name}, ${place}번째로 옮겼습니다`,
    name: '이름',
    nameError: '이름을 넣어 주세요.',
    new: '새로',
    newShortcut: (kind: string, owner: string) =>
      `${kind} ‘${owner}’${object(owner)} 만들어 바로가기가 생겼습니다`,
    newShortcutHelp: (kind: string) =>
      `꺼진 채 목록에 올라갑니다. 켜고 저장하면 대시보드 바로가기 위젯에 보이고, ${kind}${object(kind)} 지우면 함께 사라집니다.`,
    newShortcuts: (count: number) => `새 바로가기 ${count}개가 생겼습니다`,
    /** `known` tells that the plugin had others before. */
    newTitle: (plugins: string[], count: number, known: boolean) =>
      plugins.length !== 1
        ? `새 위젯 ${count}개가 생겼습니다`
        : known
          ? `‘${plugins[0]}’의 새 위젯 ${count}개가 생겼습니다`
          : `새 플러그인 ‘${plugins[0]}’의 위젯 ${count}개가 생겼습니다`,
    newWidgets: (shown: string[], hidden: string[]) =>
      [
        shown.length &&
          `처리할 일을 보여 주는 ${quoted(shown)}${topic(shown[shown.length - 1])} 켠 채 대시보드 맨 뒤에 붙었${hidden.length ? '고' : '습니다'}`,
        hidden.length &&
          `${quoted(hidden)}${topic(hidden[hidden.length - 1])} 꺼진 채 목록에만 올라갔습니다`,
      ]
        .filter(Boolean)
        .join(', ') + '.',
    off: '바로가기 위젯이 꺼져 있습니다',
    offHelp: '위 위젯 목록에서 ‘바로가기’를 켜야 대시보드에 보입니다.',
    opens: '여는 곳',
    opensHere: '이 화면',
    opensOutside: '새 창',
    order: '순서',
    plugin: '플러그인',
    remove: '빼기',
    save: '저장',
    shortcutsHelp:
      '대시보드 바로가기 위젯에 보일 링크입니다. 관리자 화면 안의 주소(/로 시작)나 https 주소를 넣을 수 있고, 바깥 주소는 새 창으로 열립니다.',
    show: (name: string) => `${name} 표시`,
    shown: '사용',
    shownColumn: '표시',
    tooMany: '바로가기는 50개까지 추가할 수 있습니다.',
    up: '위로 옮기기',
    widget: '위젯',
    widgets: '위젯',
    widgetsHelp:
      '설치한 플러그인이 내놓은 위젯입니다. 보일 위젯과 순서를 정하면 모든 관리자의 대시보드에 함께 적용됩니다. 일반 관리자에게는 쓸 수 없는 메뉴의 위젯이 보이지 않습니다.',
  },
  shortcuts: '바로가기',
  title: '대시보드',
}

const list = (names: string[]) => names.map((name) => `“${name}”`).join(', ')

const en: typeof ko = {
  all: 'View all',
  back: 'Back to the dashboard',
  chart: {
    bar: (period, count) => `${period}: ${count}`,
    empty: 'No data yet',
    first: (days) => `first bar covers ${days} ${days === 1 ? 'day' : 'days'}`,
    last: (days) => `last bar covers ${days} ${days === 1 ? 'day' : 'days'}`,
    sentence: (note) => note[0].toUpperCase() + note.slice(1),
    total: (days, count) => `Last ${days} days · ${count}`,
  },
  detail: {
    average: 'Daily average',
    busiest: 'Busiest day',
    byPart: (kind) => `By ${kind.toLowerCase()}`,
    chart: 'Chart',
    custom: 'Custom',
    days: (count) => `${count} days`,
    download: 'Download Excel',
    downloadFailed: 'Could not create the file. Try again.',
    fewer: (count) => `${count} fewer than the period before`,
    more: (count) => `${count} more than the period before`,
    menu: 'More',
    period: 'Period',
    previous: (count) => `${count} in the period before`,
    same: 'Same as the period before',
    split: 'Split',
    table: 'Table',
    title: 'Widget details',
    total: 'Total',
    totalOfPeriod: 'Total',
    view: 'View',
  },
  edit: 'Edit',
  failed: 'Could not load',
  groupings: {
    day: { column: 'Day', title: (subject) => `${subject} by day` },
    month: { column: 'Month', title: (subject) => `${subject} by month` },
    week: { column: 'Week', title: (subject) => `${subject} by week` },
  },
  more: 'Details',
  kinds: { chart: 'Chart', number: 'Number', shortcuts: 'Shortcuts' },
  none: 'There are no widgets to show',
  outside: 'opens in a new window',
  retry: 'Try again',
  settings: 'Dashboard settings',
  setup: {
    actions: 'Manage',
    address: 'Address',
    addressError: 'Start with / for an admin page or https:// for other sites.',
    addressHelp:
      'Admin pages start with /. Other sites need https and open in a new window.',
    add: 'Add',
    addTitle: 'Add shortcut',
    apply: 'Change',
    cancel: 'Cancel',
    change: 'Edit',
    changeTitle: 'Edit shortcut',
    down: 'Move down',
    empty: 'No shortcuts yet',
    failed: 'Could not save. Try again.',
    hidden: 'Off',
    kept: (kind) => `Goes with the ${kind.toLowerCase()}`,
    kind: 'Kind',
    moved: (name, place) => `${name} moved to position ${place}`,
    name: 'Name',
    nameError: 'Enter a name.',
    new: 'New',
    newShortcut: (kind, owner) =>
      `A shortcut came with the new ${kind.toLowerCase()} “${owner}”`,
    newShortcutHelp: (kind) =>
      `It is off at first. Turn it on and save to show it on the dashboard. It goes away with the ${kind.toLowerCase()}.`,
    newShortcuts: (count) => `${count} new shortcuts`,
    newTitle: (plugins, count) =>
      `${count} new ${count === 1 ? 'widget' : 'widgets'}${plugins.length === 1 ? ` from the “${plugins[0]}” plugin` : ''}`,
    newWidgets: (shown, hidden) =>
      [
        shown.length && `At the end of the dashboard: ${list(shown)}.`,
        hidden.length && `Off until you turn them on: ${list(hidden)}.`,
      ]
        .filter(Boolean)
        .join(' '),
    off: 'The shortcuts widget is off',
    offHelp: 'Turn on “Shortcuts” in the widgets above to show them.',
    opens: 'Opens in',
    opensHere: 'This window',
    opensOutside: 'New window',
    order: 'Order',
    plugin: 'Plugin',
    remove: 'Remove',
    save: 'Save',
    shortcutsHelp:
      'Links in the shortcuts widget. Use an admin address that starts with / or an https address, which opens in a new window.',
    show: (name) => `Show ${name}`,
    shown: 'On',
    shownColumn: 'Show',
    tooMany: 'You can add up to 50 shortcuts.',
    up: 'Move up',
    widget: 'Widget',
    widgets: 'Widgets',
    widgetsHelp:
      'Widgets of the installed plugins. Which ones show, and in which order, is the same for every administrator. Standard administrators do not see widgets of menus they cannot use.',
  },
  shortcuts: 'Shortcuts',
  title: 'Dashboard',
}

export type DashboardText = typeof ko

export const dashboardText = (locale: Locale): DashboardText =>
  locale === 'en' ? en : ko

/** Why the bars at the ends look different, if they cover fewer days. */
export const shortBars = (bars: Bar[], { chart }: DashboardText) => {
  const first = bars.at(0)
  const last = bars.at(-1)
  return [
    first?.partial && chart.first(first.days),
    last !== first && last?.partial && chart.last(last.days),
  ]
    .filter(Boolean)
    .join(', ')
}

const shownCount = (count: number, locale: Locale) =>
  count.toLocaleString(locale, { maximumFractionDigits: 1 })

/** Plugins name units in the plural. English has another word for one of them. */
export const unitFor = (count: number, unit: string, locale: Locale) =>
  locale === 'en' && shownCount(count, locale) === '1'
    ? unit.replace(/ies$/, 'y').replace(/s$/, '')
    : unit

/** Korean counts follow the number directly; English needs a space. */
export const withUnit = (count: number, unit: string, locale: Locale) =>
  shownCount(count, locale) +
  (locale === 'en' ? ' ' : '') +
  unitFor(count, unit, locale)
