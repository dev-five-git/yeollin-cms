import type { Locale } from '@/lib/locale'

const en = {
  actions: 'Actions',
  add: 'Add',
  added: 'The board was created.',
  address: {
    deleted: (name: string) =>
      `This is an old slug of the board ${name}. You can use it once it is removed there.`,
    help: 'Only small letters, numbers, and hyphens (-).',
    label: 'Slug',
    missing: 'Enter a slug.',
    placeholder: 'Such as: /notice',
    taken: (name: string) => `The board ${name} uses this slug.`,
    wrong: 'Use only small letters, numbers, and hyphens (-).',
  },
  alone: {
    confirm: 'Turn it on anyway',
    note: 'We recommend that you add an administrator under Accounts before you turn approval on. Nobody can approve a post of their own.',
    noteTitle: 'Add an administrator first',
    text: 'This site has only one administrator, so nobody could approve the posts that you send for review.',
    title: 'Nobody else can approve posts',
  },
  approvalOff: {
    confirm: 'Turn off and save',
    text: (count: number) =>
      `${count} ${count === 1 ? 'post that waits' : 'posts that wait'} for approval or ${count === 1 ? 'was' : 'were'} rejected will be as before the request. Published posts stay on the site.`,
    title: 'Turn off approval?',
  },
  back: 'Back to the boards',
  backToPlugins: 'Back to plugins',
  basics: 'Basics',
  board: 'Board',
  cancel: 'Cancel',
  categories: {
    add: 'Add category',
    change: 'Change category',
    count: (count: number) => `${count}`,
    countOf: (count: number) =>
      `${count} ${count === 1 ? 'category' : 'categories'}`,
    deleteText: (count: number) =>
      `${count.toLocaleString()} ${count === 1 ? 'post' : 'posts'} with this category will stay and have no category. It takes effect once you save.`,
    deleteTitle: 'Delete this category?',
    down: 'Move down',
    fallback: (language: string) =>
      `If this is empty, the site gets the name in ${language}.`,
    help: 'Sorts posts into categories. If this is off, the site does not get them either. They return when it is on again.',
    label: 'Categories',
    missing: 'Enter a name for the category.',
    moved: (name: string, place: number) => `${name}: now number ${place}`,
    name: 'Name',
    order: 'Order',
    placeholder: 'Such as Recruitment',
    postCount: (count: number) => `${count}`,
    posts: 'Posts',
    postsIn: (count: number) =>
      `${count.toLocaleString()} ${count === 1 ? 'post' : 'posts'}`,
    taken: 'There is a category with this name.',
    title: 'Category',
    up: 'Move up',
  },
  change: 'Change',
  clear: 'Clear conditions',
  close: 'Close',
  create: 'Create',
  delete: 'Delete',
  deleted: 'The board was deleted.',
  deleteFailed: 'Could not delete. Try again.',
  deleteText: {
    gone: (count: number) =>
      count
        ? `${count} ${count === 1 ? 'post' : 'posts'} and their attachments will be deleted as well. This cannot be undone.`
        : 'This cannot be undone.',
    kept: (count: number, published: boolean) =>
      count
        ? `${count} ${count === 1 ? 'post goes' : 'posts go'} to the trash as well. You can restore the board with its posts for 30 days.${published ? ' Published posts disappear from the site at once.' : ''}`
        : 'You can restore it from the trash for 30 days.',
  },
  deleteTitle: 'Delete this board?',
  empty: 'There are no boards yet',
  failed: 'Could not load the boards',
  gone: 'Another administrator has deleted this board.',
  hide: {
    confirm: 'Make it private',
    text: (count: number) =>
      `Once you save, ${count} published ${count === 1 ? 'post disappears' : 'posts disappear'} from the site, and attachments can no longer be opened. Posts are not deleted and return when the board is public again.`,
    title: 'Make this board private?',
  },
  inMenu: 'In the menu',
  inMenuOf: (name: string) => `${name}: show in the menu`,
  notInMenu: 'Not in the menu',
  list: 'Boards',
  menu: {
    help: "If this is off, the menu does not show the group 'Boards' at all. The list below decides about each board.",
    label: 'Show in the menu',
    title: 'Menu',
  },
  menuOf: (name: string) => `${name}: actions`,
  postList: 'Posts',
  postsOf: (name: string, count: number) =>
    `${name}: ${count.toLocaleString()} ${count === 1 ? 'post' : 'posts'}`,
  moveFailed: 'Could not save. Try again.',
  name: {
    label: 'Name of the board',
    missing: 'Enter a name for the board.',
    placeholder: 'Enter a name for the board',
  },
  new: 'Create board',
  newTitle: 'New board',
  none: 'No results',
  off: 'Off',
  oldAddresses: {
    help: 'If the site asks for one of these addresses, it learns the current one.',
    remove: (address: string) => `Remove ${address}`,
    title: 'Old addresses',
    until: (day: string) => `Used until ${day}`,
  },
  on: 'On',
  orderHelp:
    "Boards that show in the menu appear under 'Boards' in this order.",
  private: 'Private',
  public: 'Public',
  retry: 'Try again',
  save: 'Save',
  saved: 'Saved.',
  saveFailed: 'Could not save. Try again.',
  search: 'Search by name',
  settings: 'Settings',
  settingsOf: (name: string) => `${name} settings`,
  slug: {
    from: 'Old address',
    remember: 'Remember the old address',
    rememberHelp:
      'If the site asks for the old address, it learns the new one. The site itself has to send visitors there.',
    text: 'This board has published posts. People who come through the old address may not find them.',
    title: 'Change the address of the board?',
    to: 'New address',
  },
  states: { complete: 'Complete', missing: 'Missing' },
  title: 'Board settings',
  total: (count: number) => `${count.toLocaleString()} in total`,
  visibility: { all: 'All', label: 'Visibility' },
  writing: {
    approval: 'Approval',
    approvalHelp:
      'If this is on, people send posts for review instead of publishing them.',
    attachments: 'Attachments',
    attachmentsHelp: (most: number) =>
      `They can be opened as long as the post is on the site. One file may have up to ${most} MB. If this is off, files that are there already can still be opened.`,
    attachmentsOn: 'Allowed',
    megabytes: 'MB at most',
    megabytesOf: 'Largest attachment in MB',
    periods: 'End of posts',
    periodsHelp:
      'Posts can have a last day. If you turn this off, days that are set already stay.',
    pinning: 'Pinned posts',
    pinningHelp:
      'Keeps important posts at the top of the list. If this is off, they are sorted by date like the others. They return when it is on again.',
    public: 'Public',
    publicHelp:
      'If this is off, the site does not get the posts of this board.',
    publicOff: 'Private',
    title: 'Posts',
    wrongMegabytes: (most: number) => `Enter a number from 1 to ${most}.`,
  },
}

export type BoardsText = typeof en

const ko: BoardsText = {
  actions: '작업',
  add: '추가',
  added: '게시판을 만들었습니다.',
  address: {
    deleted: (name) =>
      `'${name}' 게시판의 옛 주소입니다. 그 게시판에서 빼면 쓸 수 있습니다.`,
    help: '영문 소문자·숫자·하이픈(-)만 쓸 수 있습니다.',
    label: '주소 이름',
    missing: '주소 이름을 입력하세요.',
    placeholder: '예: /notice',
    taken: (name) => `${name} 게시판이 쓰고 있는 주소 이름입니다.`,
    wrong: '영문 소문자·숫자·하이픈(-)만 쓸 수 있습니다.',
  },
  alone: {
    confirm: '그래도 켜기',
    note: '관리자 계정에서 관리자를 추가한 뒤 승인 절차를 켜는 것을 권합니다. 자기가 요청한 글은 직접 승인할 수 없습니다.',
    noteTitle: '관리자를 먼저 추가하세요',
    text: '이 사이트의 관리자는 1명뿐이라 검토 요청한 글을 승인할 사람이 없습니다.',
    title: '승인할 다른 관리자가 없습니다',
  },
  approvalOff: {
    confirm: '끄고 저장',
    text: (count) =>
      `검토 요청 중이거나 반려된 글 ${count}건은 요청 전으로 돌아갑니다. 이미 게시된 글은 사이트에 그대로 보입니다.`,
    title: '승인 절차를 끌까요?',
  },
  back: '게시판 설정으로 돌아가기',
  backToPlugins: '플러그인 목록으로 돌아가기',
  basics: '기본 정보',
  board: '게시판',
  cancel: '취소',
  categories: {
    add: '분류 추가',
    change: '분류 수정',
    count: (count) => `${count}개`,
    countOf: (count) => `분류 ${count}개`,
    deleteText: (count) =>
      `이 분류를 쓰는 글 ${count.toLocaleString()}건은 지워지지 않고 '분류 없음'이 됩니다. [저장]을 눌러야 반영됩니다.`,
    deleteTitle: '분류를 삭제할까요?',
    down: '아래로',
    fallback: (language) => `비우면 ${language} 이름을 보냅니다.`,
    help: '글을 분류로 나눕니다. 끄면 사이트에도 분류가 나오지 않고, 다시 켜면 돌아옵니다.',
    label: '분류',
    missing: '분류 이름을 입력하세요.',
    moved: (name, place) => `${name}: ${place}번째로 옮김`,
    name: '이름',
    order: '순서',
    placeholder: '예: Recruitment',
    postCount: (count) => `${count}건`,
    posts: '글 수',
    postsIn: (count) => `글 ${count.toLocaleString()}건`,
    taken: '이미 있는 분류입니다.',
    title: '분류',
    up: '위로',
  },
  change: '수정',
  clear: '조건 지우기',
  close: '닫기',
  create: '만들기',
  delete: '삭제',
  deleted: '게시판을 삭제했습니다.',
  deleteFailed: '삭제하지 못했습니다. 다시 시도해 주세요.',
  deleteText: {
    gone: (count) =>
      count
        ? `글 ${count}건과 첨부 파일도 함께 지워집니다. 삭제하면 되돌릴 수 없습니다.`
        : '삭제하면 되돌릴 수 없습니다.',
    kept: (count, published) =>
      count
        ? `글 ${count}건도 함께 휴지통으로 갑니다. 휴지통에서 30일 동안 복원할 수 있고, 글도 함께 돌아옵니다.${published ? ' 게시 중인 글은 사이트에서도 바로 사라집니다.' : ''}`
        : '휴지통에서 30일 동안 복원할 수 있습니다.',
  },
  deleteTitle: '게시판을 삭제할까요?',
  empty: '아직 만든 게시판이 없습니다',
  failed: '게시판을 불러오지 못했습니다',
  gone: '다른 관리자가 이미 삭제한 게시판입니다.',
  hide: {
    confirm: '비공개로 바꾸기',
    text: (count) =>
      `저장하면 게시 중인 글 ${count}건이 사이트에서 빠지고 첨부 파일도 열리지 않습니다. 글은 지워지지 않고 다시 공개하면 돌아옵니다.`,
    title: '게시판을 비공개로 바꿀까요?',
  },
  inMenu: '메뉴 표시',
  inMenuOf: (name) => `${name} 메뉴 표시`,
  notInMenu: '메뉴 표시 안 함',
  list: '게시판 목록',
  menu: {
    help: "끄면 왼쪽 메뉴에서 '게시판' 묶음 전체를 숨깁니다. 게시판마다 메뉴에 보일지는 아래 목록에서 정합니다.",
    label: '메뉴 표시',
    title: '메뉴',
  },
  menuOf: (name) => `${name} 작업`,
  postList: '글 목록',
  postsOf: (name, count) => `${name} 글 ${count.toLocaleString()}건`,
  moveFailed: '저장하지 못했습니다. 다시 시도해 주세요.',
  name: {
    label: '게시판 이름',
    missing: '게시판 이름을 입력하세요.',
    placeholder: '게시판 이름을 입력하세요',
  },
  new: '게시판 만들기',
  newTitle: '새 게시판',
  none: '검색 결과가 없습니다',
  off: '사용 안 함',
  oldAddresses: {
    help: '사이트가 이 주소를 찾으면 지금 주소를 알려 줍니다.',
    remove: (address) => `${address} 빼기`,
    title: '옛 주소',
    until: (day) => `${day}까지 사용`,
  },
  on: '사용',
  orderHelp:
    "메뉴 표시를 켠 게시판이 왼쪽 메뉴 '게시판' 아래에 이 순서대로 보입니다.",
  private: '비공개',
  public: '공개',
  retry: '다시 시도',
  save: '저장',
  saved: '저장했습니다.',
  saveFailed: '저장하지 못했습니다. 다시 시도해 주세요.',
  search: '게시판 이름으로 검색',
  settings: '설정',
  settingsOf: (name) => `${name} 설정`,
  slug: {
    from: '옛 주소',
    remember: '옛 주소 기억하기',
    rememberHelp:
      '사이트가 옛 주소를 찾으면 새 주소를 알려 줍니다. 방문자를 새 주소로 보내는 것은 사이트에서 처리합니다.',
    text: '글이 게시된 게시판이라, 바꾸면 옛 주소로 들어온 사람이 글을 찾지 못할 수 있습니다.',
    title: '게시판 주소를 바꿀까요?',
    to: '새 주소',
  },
  states: { complete: '완료', missing: '미작성' },
  title: '게시판 설정',
  total: (count) => `총 ${count.toLocaleString()}개`,
  visibility: { all: '공개 전체', label: '공개' },
  writing: {
    approval: '승인 절차',
    approvalHelp: '켜면 게시 대신 검토 요청을 보냅니다.',
    attachments: '첨부 파일',
    attachmentsHelp: (most) =>
      `글이 사이트에 보이는 동안에만 열립니다. 파일 하나의 크기는 ${most}MB까지 정할 수 있습니다. 꺼도 이미 올린 파일은 계속 열립니다.`,
    attachmentsOn: '허용',
    megabytes: 'MB까지',
    megabytesOf: '첨부 파일 최대 크기(MB)',
    periods: '게시 기간',
    periodsHelp:
      '글마다 끝나는 날을 정할 수 있습니다. 꺼도 이미 정한 기간은 그대로 지킵니다.',
    pinning: '상단 고정',
    pinningHelp:
      '중요한 글을 목록 맨 위에 둡니다. 끄면 고정한 글도 날짜 순서대로 나오고, 다시 켜면 돌아옵니다.',
    public: '공개',
    publicHelp: '끄면 이 게시판의 글을 사이트에 보내지 않습니다.',
    publicOff: '비공개',
    title: '글쓰기 설정',
    wrongMegabytes: (most) => `1~${most} 사이로 입력하세요.`,
  },
}

const TEXT = { en, ko }

export const boardsText = (locale: Locale): BoardsText => TEXT[locale]
