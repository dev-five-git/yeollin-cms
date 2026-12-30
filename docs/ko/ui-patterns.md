# 화면 패턴·컴포넌트

플러그인의 관리자 화면을 만들 때 따르는 규칙입니다. 이대로 만들면 다른 플러그인과 모양, 문구, 누르는 방법이 같아져서 운영자가 화면마다 새로 배우지 않아도 됩니다.

- 시안: [열린 CMS Figma](https://www.figma.com/design/xWudKBzW2M667QekN3bSii/?node-id=10-23342)의 `03_Patterns`(공통 규칙)와 `30_Screens`(화면별 시안과 명세)
- 컴포넌트: `packages/app/src/components`. 플러그인에서는 `@/components/...`로 가져옵니다.
- `[10:23696]` 같은 번호는 Figma 노드이고, 누르면 그 시안이 열립니다. 번호가 없는 규칙은 시안에 그림이 없는 문구, 접근성, 코드 사용 규칙입니다.
- 함께 볼 문서: [플러그인 만들기](plugin-authoring.md)
- 코드 예는 저장소의 실제 파일에서 옮긴 것이고, 첫 줄이 그 파일입니다. `// …`는 줄인 곳입니다. 처음부터 끝까지 보려면 예제 플러그인
  `plugins/example-memo-plugin`(목록, 등록, 삭제)과 `plugins/example-plugin`(설정)을 여세요.

## 먼저 지킬 것

1. **공통 컴포넌트를 먼저 씁니다.** 없으면 `@devup-ui/components`를, 그래도 없으면 `@devup-ui/react`로 만듭니다. 버튼, 입력칸, 창, 표를 새로 그리지 않습니다.
2. **색과 글자는 토큰으로만 씁니다.** 어두운 화면은 토큰이 알아서 바꿉니다. 색 값을 직접 적으면 어두운 화면에서 읽히지 않을 수 있습니다.
3. **누르면 결과가 보여야 합니다.** 기다리는 중, 성공, 실패를 모두 화면에 보여 줍니다.
4. **쓰던 내용을 잃지 않게 합니다.** 저장에 실패해도 입력은 그대로 두고, 저장하지 않고 나가면 먼저 묻습니다.
5. **한국어와 영어를 함께 적습니다.** 영어가 더 길 때가 많으니 두 언어로 폭을 확인합니다.

## 화면 틀

`PageBody`(`layout/PageBody`)가 제목, 여백, 최대 폭, 브라우저 탭 이름을 맡습니다. 모든 화면은 이것으로 시작합니다.

| 종류 | 최대 폭 | 쓰는 법 |
|---|---|---|
| 목록, 상세, 편집, 대시보드 | 1440px | `PageBody` [126:210862] |
| 설정, 짧은 폼 | 1040px | `PageBody narrow` [126:210861] |

| 속성 | 쓰임 |
|---|---|
| `action` | 제목 줄 끝의 버튼. 주요 버튼(파란색)은 한 화면에 하나만 둡니다. |
| `back` | 상세와 편집 화면의 뒤로 가기. 어디로 가는지 이름을 적습니다. |
| `badge` | 제목 옆의 상태 배지 |
| `note` | 화면을 쓰기 전에 알아야 할 한 줄 |
| `item` | 목록과 상세가 한 화면에 있을 때, 휴대폰에서 상세만 보여 주고 목록으로 돌아가는 버튼을 둡니다. [124:195694] |

가장 간단한 화면과, 상세 화면의 제목 줄입니다.

```tsx
// plugins/example-plugin/ui/Example.tsx
<PageBody title={title}>
  <Card title={welcome.title}>
    <Text color="$text" typography="body" wordBreak="keep-all">
      {welcome.text}
    </Text>
  </Card>
</PageBody>
```

```tsx
// plugins/members/ui/MemberScreen.tsx
back={{ href: listAddress, label: text.back }}
badge={<Badge tone={STATUS_TONES[status]}>{text.statuses[status]}</Badge>}
title={name ?? text.nameless}
```

### 화면 폭

| 폭 | 메뉴 | 화면 |
|---|---|---|
| 640px 미만 | 왼쪽에서 나오는 서랍 | 휴대폰. 한 칸으로 쌓고, 표는 카드로 바꿉니다. [124:195685] |
| 640~1023px | 위쪽 가로 메뉴 | 표를 유지합니다. 넘치는 칸은 표 안에서만 옆으로 밀어 봅니다. [212:48380] |
| 1024px 이상 | 왼쪽 메뉴 240px | PC [126:210858] |

배열로 값을 적으면 앞에서부터 0, 640, 1024, 1280, 1536, 1920px에 쓰입니다. 예: `p={['16px', '24px']}`

## 목록 화면

위에서 아래로 이 순서입니다.

1. **제목 줄:** 제목과 [추가] 버튼. 엑셀 내려받기처럼 덜 쓰는 것은 [⋮] 메뉴에 넣습니다. [10:28342] [124:195690]
2. **도구 줄:** 상태를 고르는 버튼 → 검색 → 나머지 필터 → 기간. 목록보다 먼저 정해야 하는 것(응답함의 폼 등)이 있으면 그것이 맨 앞입니다. [10:23696] [124:195691]
3. **목록:** PC는 표, 휴대폰은 카드 [124:195692]
4. **맨 아래:** 총 개수, 쪽 번호, 한 쪽 개수 [127:211968]

| 하는 일 | 컴포넌트 |
|---|---|
| 검색과 필터. 휴대폰에서는 필터가 아래 시트로 바뀝니다. | `list/ListTools` [10:23696] [212:48499] |
| 정렬하고 고르고 여는 목록(표와 카드) | `list/EntryTable` [10:8626] [10:28342] |
| 이미 있었던 일의 목록(이력) | `common/HistoryTable` |
| 총 개수와 쪽 번호 | `list/ListPages` [127:211968] |
| 여러 건 고르기와 처리 | `list/use-selection`, `list/SelectionBar` [10:9131] |
| 행의 [⋮] 메뉴. 휴대폰에서는 아래 시트입니다. | `common/ActionMenu` [238:67476] |
| 순서 바꾸기 | `list/OrderButtons` |
| 조건을 주소에 남기기 | `useListQuery`(`@/lib/list-query`) |

표와 카드를 함께 그립니다. 폭이 없는 칸 하나가 남는 폭을 씁니다.

```tsx
// plugins/example-memo-plugin/ui/Memos.tsx
<EntryTable
  addressOf={addressOf}
  card={(memo) => (
    <>
  // …
  columns={[
    // The one without a width takes what the others leave.
    // …
      title: text.titleField,
    },
    {
      cell: (memo) => <CellText>{day(memo)}</CellText>,
      key: 'updated',
      title: text.updated,
      width: '140px',
    },
  // …
  empty={
    <ListMessage icon={<NoteIcon size={24} />} title={text.empty}>
      {addButton}
    </ListMessage>
  }
  entries={data}
  failed={Boolean(error)}
  // …
  nameOf={(memo) => memo.title}
  // …
  onRetry={() => void refetch()}
// …
  rowHeight="64px"
  stale={isPlaceholderData}
  total={total}
  totalText={text.total(total)}
/>
```

### 규칙

- **조건:** 검색은 입력을 멈추면 저절로 됩니다. 조건을 바꾸면 첫 쪽부터 다시 봅니다. 상세를 열었다가 돌아오면 필터, 검색어, 쪽 번호가 그대로 있어야 합니다. [10:23696]
- **표의 폭:** 제목이나 이름 칸 하나가 남는 폭을 채우고, 나머지 칸은 폭을 정합니다. [126:210864] 1280px부터는 옆으로 밀지 않아도 모든 칸이 보여야 합니다. [212:48389]
- **표의 행:** 누르면 열리는 화면이 있으면 행 어디를 눌러도 열립니다(`pressRow`, `pressRowLink`). 마우스를 올리면 `$rowHover`로 바뀝니다. 글자를 끌어서 고를 때는 열리지 않습니다. 열리는 것이 없는 표는 색과 커서를 바꾸지 않습니다. [383:138848]
- **체크박스, 토글, 더보기만 있는 칸:** 칸 전체가 그 기능을 합니다(`wholeCell`). 버튼이 둘 이상인 칸은 `data-own`을 붙여 버튼만 눌리게 합니다. [383:138848]
- **휴대폰 카드:** 제목, 보조 정보 한 줄, 상태 배지, 버튼 순서입니다. 보조 정보는 가운뎃점(·)으로 나눕니다. 체크박스, 스위치, 버튼을 뺀 카드의 어디를 눌러도 상세가 열립니다. 누르면 열리는 화면이 없는 목록(리다이렉트 등)은 카드를 누를 수 없게 둡니다. [124:195692]
- **총 개수:** 천 단위에 쉼표를 넣고 세는 말을 맞춥니다. 예: 총 1,204건, 총 3,482명, 총 12개 [127:211968]
- **쪽 번호:** 한 쪽뿐이면 숨깁니다. 한 쪽 개수는 20·50·100개이고, 전체가 20건 이하이면 숨깁니다. 휴대폰에는 한 쪽 개수를 두지 않습니다. [127:211968]
- **여러 건 처리:** 하나라도 고르면 화면 아래에 작업 바가 나옵니다. 전체 선택은 지금 보이는 쪽만 고릅니다. 일부가 실패하면 실패한 것만 고른 채로 둡니다. [10:9131] [224:53494]
- **거른 채로 들어오기:** 다른 화면에서 한 사람이나 한 항목으로 거른 목록을 열 때는 `ListTools`의 `only`로 "회원 sky1004 [조건 지우기]"처럼 보여 줍니다. [325:189845]

상세가 있는 목록은 이렇게 조건을 주소에 남깁니다. 상세를 열었다가 돌아와도 그대로입니다.

```tsx
// plugins/popups/ui/Popups.tsx
const { change, query } = useListQuery<'showing'>({ filters: ['showing'] })
const showing = SHOWINGS.find((state) => state === query.showing) ?? ''
const { data, error, refetch } = useQuery(popupsQuery({ ...query, showing }))
// …
const addressOf = (id: string) => {
  const next = new URLSearchParams({ edit: id })
  if (showing) next.set('showing', showing)
  if (query.page > 1) next.set('page', String(query.page))
  return `${POPUPS_PATH}?${next}`
```

조건이 바뀌면 첫 쪽부터 다시 봅니다.

```tsx
// plugins/redirects/ui/Redirects.tsx
/** Other conditions start at the first page again. */
const change = (next: Partial<RedirectConditions>) =>
  setConditions({ ...conditions, page: 1, ...next })
  // …
  <ListTools
    filters={[]}
    onChange={() => change({ search: '' })}
    onSearch={(search) => change({ search })}
    placeholder={text.search}
    search={conditions.search}
  />
  // …
  <ListPages
    onChange={(page) => change({ page })}
    onPageSize={(pageSize) => change({ pageSize })}
    page={conditions.page}
    pageSize={conditions.pageSize}
    total={total}
    totalText={text.total(total)}
  />
```

### 목록이 비었을 때

네 가지를 나눠서 보여 줍니다. 목록 자리에만 넣고, 제목과 도구 줄은 그대로 둡니다. 불러오는 중을 뺀 세 가지는 `list/ListMessage`를 씁니다.

| 상황 | 문구 예 | 버튼 |
|---|---|---|
| 불러오는 중 | 뼈대 줄(`common/Skeleton`). 1초 안에 끝나면 보이지 않습니다. | 없음 [10:23733] |
| 아직 하나도 없음 | 아직 만든 폼이 없습니다 | 첫 항목을 만드는 버튼 [10:23746] |
| 조건에 맞는 것이 없음 | 조건에 맞는 항목이 없습니다 | [조건 지우기] [10:23759] |
| 불러오지 못함 | 목록을 불러오지 못했습니다 | [다시 시도] [10:23772] |

불러오지 못한 것을 "없습니다"로 보여 주면 안 됩니다. 데이터가 사라진 것으로 오해합니다.

처음부터 불러오지 못했을 때만 자리를 바꿉니다. 이미 보여 준 것이 있으면 그대로 둡니다.

```tsx
// plugins/example-plugin/ui/Items.tsx
{error && !data ? (
  <ListMessage
    failed
    icon={<WifiSlashIcon size={24} />}
    title={text.failed}
  >
    <Button
      icon={<ArrowCounterClockwiseIcon aria-hidden="true" size={20} />}
      onClick={() => void refetch()}
      variant="secondary"
    >
      {text.retry}
    </Button>
  </ListMessage>
) : data ? (
```

## 상세 화면

- 제목 줄에 뒤로 가기, 제목, 상태 배지, 버튼을 둡니다. [10:34856] [10:33731]
- 내용은 카드(`common/Card`)로 나눕니다. 값만 보여 주는 카드는 `common/InfoTable`을 씁니다.
- 1280px 이상에서는 두 칸입니다. 왼쪽은 주된 내용, 오른쪽 400px은 상태와 처리입니다. 그보다 좁으면 오른쪽 칸이 아래로 내려갑니다. [212:48391]
- 여러 관리자가 남기는 메모는 `notes/NotesCard`를 씁니다. [10:23617]
- 항목이 이미 없어졌으면 `error/MissingRecord`로 알리고 목록으로 가는 버튼을 둡니다. [294:179204]
- 카드 하나만 불러오지 못했으면 그 카드 안에 까닭과 [다시 시도]를 둡니다. 카드를 숨기지 않습니다. [292:171268]

없어진 항목과, 1280px부터 두 칸이 되는 배치입니다.

```tsx
// plugins/inquiries/ui/InquiryScreen.tsx
if (error instanceof ContentRequestError && error.status === 404) {
  return <MissingRecord listAddress={listAddress} text={text.missing} />
}
```

```tsx
// plugins/members/ui/MemberScreen.tsx
  alignItems="stretch"
  flexDirection={['column', null, null, 'row']}
  gap={['16px', '24px']}
>
  // …
  <Box flexShrink={0} w={['100%', null, null, '400px']}>
```

목록에서 하나를 골라 옆에 바로 여는 화면(응답함, 미디어)은 1024px 이상에서 두 칸, 640~1023px에서 목록 위에 겹치는 패널, 휴대폰에서 목록 → 상세 두 단계입니다. [10:15399] [10:13351] [212:48390]

## 등록과 수정

| 무엇을 등록하나 | 방법 | 예 |
|---|---|---|
| 입력칸이 몇 개뿐이고 언어별 내용이 없음 | 목록 위에 여는 창 | 리다이렉트, 웹훅, 관리자 계정 [10:39384] |
| 본문, 이미지, 언어별 내용이 있음 | 따로 있는 화면 | 게시글, FAQ, 배너, 팝업 [10:30650] [10:11695] |

- 언어별로 쓰는 항목은 `entry/EntryEditor`를 씁니다. 언어 탭, 번역 완료, 저장 충돌, 삭제가 들어 있습니다. 이미지를 언제 보여 줄지 정하는 것(배너, 팝업)은 `shown/ShownEditor`입니다. [10:30650]
- 언어 탭(`content/LanguageTabs`)에는 미작성, 작성 중, 완료, 원문 바뀜을 글자로 적습니다. 기본 언어가 아닌 언어는 번역 완료에 체크해야 사이트에 나갑니다. 기본 언어에는 이 체크가 없습니다. [10:23644] [10:4182]
- 화면으로 만들 때 옆 카드(`content/SideCard`)는 400px이고 1280px 이상에서 옆에 놓입니다. 본문을 길게 쓰는 게시글과 페이지는 360px이고 1024px 이상에서 옆에 놓입니다. 그보다 좁으면 본문 아래로 내려갑니다. [212:48391]
- 휴대폰에서는 저장 버튼을 화면 아래에 고정합니다(`common/BottomBar`). 버튼은 두 개까지 두고, 삭제는 제목 옆 [⋮]에 넣습니다. [124:195690]

칸이 몇 개뿐인 창입니다. [취소]는 X와 똑같이 닫힙니다(`useCloseModal`).

```tsx
// plugins/example-memo-plugin/ui/MemoDialog.tsx
<ModalForm
  changed={Object.keys(changedFields(begun, draft)).length > 0}
  onSubmit={(event) => void save(event)}
>
  <ModalBody>
    <TextField
      error={errors.title}
      id="memo-title"
      label={text.titleField}
      onChange={({ currentTarget }) => write('title', currentTarget.value)}
      value={draft.title}
    />
// …
  <ModalActions>
    <Button onClick={close} variant="secondary">
      {text.cancel}
    </Button>
    <Button aria-busy={saving} disabled={saving} type="submit">
      {memo ? text.save : text.add}
    </Button>
  </ModalActions>
</ModalForm>
```

### 입력칸

| 종류 | 컴포넌트(`common/`) |
|---|---|
| 한 줄 글, 비밀번호 | `TextField`, `PasswordField` [10:3822] |
| 여러 줄 글 | `TextArea` [10:3950] |
| 고르기 | 많으면 `SelectField`, 서너 개면 `RadioGroup`, 화면을 바로 거르면 `SegmentedControl` [10:3928] [10:4033] |
| 켜고 끄기 | 바로 적용되면 `Switch`, [저장]을 눌러야 적용되면 `LabeledCheckbox`나 설정 화면의 `Switch` [10:4069] [10:4000] |
| 날짜, 기간, 시각 | `DayField`, `PeriodField`, `TimeField` |

- 이름은 늘 칸 위에 보입니다. 안내 글(placeholder)로 이름을 대신하지 않습니다. 이름이 이미 표의 머리에 있으면 `hideLabel`을 씁니다. [10:4389]
- 설명은 이름 바로 아래(`help`), 고른 값에 대한 말은 칸 아래(`note`)입니다. [36:27931]
- 꼭 채우지 않아도 되는 칸에만 (선택)을 붙입니다.
- 스위치 옆의 글은 지금 상태입니다. 켜지면 "사용", 꺼지면 "사용 안 함"입니다. `words`에 두 글을 함께 적습니다. 글을 눌러도 켜지고 꺼집니다. 화면 읽기 프로그램이 읽는 이름(`label`)은 스위치 옆이나 위에 보이는 제목과 똑같이 씁니다. 켜고 꺼도 바뀌지 않습니다. 제목이 없으면 먼저 제목을 보여 줍니다. 목록과 표에서는 줄마다 제목이 같으니 그 줄의 이름을 함께 넣습니다. 예: "공지사항 메뉴 표시" [54:31276]
- 스위치를 껐을 때 쓰이지 않는 칸은 `Fold`로 접습니다. 접힌 칸은 검사하지도 저장하지도 않고, 저장해 둔 값은 지우지 않습니다. 꺼도 쓰이는 칸은 접지 않습니다. [54:31276]

```tsx
// plugins/example-plugin/ui/ExampleSettings.tsx
<Switch
  checked={Boolean(now?.maintenanceMode)}
  label={text.maintenance}
  onChange={(maintenanceMode) =>
    setChanges({ ...changes, maintenanceMode })
  }
  words={text}
/>
```

### 저장할 때

1. **검사:** 저장을 누를 때 모든 칸을 검사합니다. 틀린 칸 아래에 까닭과 고치는 방법을 적고(`error`), 첫 번째로 틀린 칸으로 초점을 옮깁니다. 알림에는 틀린 칸의 개수를 적습니다. 예: 입력 내용을 확인하세요 (2개). 저장 버튼을 미리 꺼 두지 않습니다. [10:23830]
2. **기다리는 중:** 버튼에 `aria-busy`와 `disabled`를 함께 줍니다. 공통 `Button`이 꺼진 모양으로 바꾸고 키보드 초점은 남겨 둡니다. [10:23796]
3. **성공:** `showToast('저장했습니다.')`. 창이면 닫습니다. [10:23864]
4. **실패:** 입력은 그대로 두고 `showToast(까닭, 'error')`로 알립니다. 같은 버튼으로 바로 다시 누를 수 있어야 합니다. [10:23794]
5. **두 번 눌림:** 새로 만드는 요청은 `useMakeOnce`(`@/lib/make-once`)로 보냅니다. 답을 받지 못해 다시 눌러도 하나만 만들어집니다. [10:23796]
6. **나가기:** 바꾼 것이 있는 동안 `common/LeaveGuard`를 띄워 둡니다. 버튼으로 다른 화면에 갈 때는 `useVisit`(`@/lib/leave`)을 써야 이 물음이 나옵니다. [10:23407] 저장하거나 지운 뒤 목록으로 갈 때는 `useMoveOn`(`@/lib/leave`)을 씁니다. `router.push`로 가면 브라우저의 뒤로 가기에서 빈 편집 화면이나 지운 글의 화면이 다시 열립니다. 저장하면 남는 글이나 설정을 바꾸는 창도 같습니다. 찾기, 고르기, 확인만 하는 창은 묻지 않고, [취소], X, Esc로 닫을 때도 묻지 않습니다. [10:23407] 창에서는 `LeaveGuard`를 직접 넣지 않고 `ModalForm`에 `changed`를 넘깁니다. 묻지 않는 창에도 `changed={false}`를 적습니다. 임시 비밀번호처럼 한 번만 보여 주는 값은 `ModalGuard`에 물을 글을 함께 넘깁니다.
7. **다른 관리자와 겹침:** 먼저 저장한 사람과 시각을 알리고, 최신 내용과 비교하거나 그래도 저장하게 합니다(`content/ConflictNotice`, `content/ConflictCompare`). [56:39268] [225:56042] [225:56084]

1~6번을 코드로 보면 이렇습니다.

```tsx
// plugins/example-memo-plugin/ui/MemoDialog.tsx
/** Shows what is wrong in every field, and whether something is. */
const refuse = () => {
  const wrong: Partial<MemoDraft> = {
    ...(!draft.title.trim() && { title: text.titleMissing }),
    ...(!draft.content.trim() && { content: text.contentMissing }),
  }
  setErrors(wrong)
  const count = Object.keys(wrong).length
  if (count === 0) return false
  showToast(text.check(count), 'error')
  const first = wrong.title ? 'memo-title' : 'memo-content'
  document.getElementById(first)?.focus()
  return true
}
  // …
  if (saving || refuse()) return
  setSaving(true)
  // …
  await once.make(draft, {
    changed: changedFields,
    create: createMemo,
    goOn: changeMemo,
  })
    // …
    await client.invalidateQueries(memosQuery)
    showToast(text.saved)
    close()
    // …
    // The dialog stays with what the person has written.
    const isGone =
      cause instanceof ContentRequestError && cause.status === 404
    showToast(isGone ? text.gone : text.saveFailed, 'error')
    setSaving(false)
```

```tsx
// plugins/media/ui/MediaSettings.tsx
{(edited || inMenu.changed) && <LeaveGuard />}
```

```tsx
// plugins/example-memo-plugin/ui/Memos.tsx
onClick={() => visit(addressOf('new'))}
```

## 설정 화면

- 플러그인에 `settings`를 적으면 설정 화면이 저절로 만들어집니다. 모양을 바꿔야 할 때만 `app/settings/page.tsx`를 만듭니다. 방법은 플러그인 만들기의 [Typed plugin settings](../plugin-authoring.md#typed-plugin-settings)에 있습니다. [10:40302]
- 직접 만들 때는 `settings/SettingsBody` 안에 카드를 놓고, 줄마다 `common/FormRow`를 씁니다. [저장]은 화면에 하나이고 휴대폰에서는 아래에 고정됩니다.
- 메뉴에 보일지 정하는 `settings/MenuCard`를 맨 앞에 둡니다. [10:40302]
- 바꾼 것만 보냅니다(`saveSettings`, `@/lib/settings`). 그사이 다른 관리자가 바꾼 것이 있으면 `savedNotice`로 알립니다.
- 끄거나 줄여서 데이터가 지워지는 설정은 저장하기 전에 무엇이 몇 건 지워지는지 묻습니다. [238:63634]

직접 만든 설정 화면입니다.

```tsx
// plugins/example-plugin/ui/ExampleSettings.tsx
const { others, settings } = await saveSettings(PATH, data, changes)
client.setQueryData(settingsQuery.queryKey, settings)
setChanges({})
// Says so if someone else has changed something in the meantime.
showToast(savedNotice(locale, moved || others))
// …
<SettingsBody
  changed={inMenu.changed || edited}
// …
  onSave={() => void save()}
  ready={Boolean(data)}
  saving={saving}
  title={text.title}
>
  <MenuCard inMenu={inMenu} />
  <Card>
    // …
    <FormRow help={text.messageHelp} id={MESSAGE} label={text.message}>
      <TextInput
        aria-describedby={rowHelp(MESSAGE)}
        id={MESSAGE}
        onChange={({ currentTarget }) =>
          setChanges({ ...changes, homepageMessage: currentTarget.value })
        }
        value={now?.homepageMessage ?? ''}
      />
    </FormRow>
```

## 창

`common/Modal` 안에 `ModalBody`와 `ModalActions`를 넣습니다. 입력칸이 있으면 `ModalForm`으로 감쌉니다. 예, 아니요만 물을 때는 `common/Question`이 간단합니다. [10:4444]

| 폭 | 속성 | 쓰임 |
|---|---|---|
| 440px | `small` | 짧은 확인 |
| 480px | 없음 | 보통 |
| 520px | `long` | 긴 글 |
| 560 · 640 · 680 · 880px | `pairs` · `table` · `medium` · `wide` | 나란한 칸, 표, 이미지 고르기, 두 칸. 휴대폰에서는 전체 화면 |

- **닫기:** Esc, X, [취소], 흐린 바탕을 눌러 닫습니다. 바탕을 눌렀을 때 쓰던 것이 있으면 먼저 묻습니다. 멈출 수 없는 일을 하는 동안에는 `locked`로 막습니다. 닫는 것이 곧 대답이 되거나 하던 일을 멈추는 창은 `stays`로 바탕만 막습니다. [212:48378]
- **버튼:** 오른쪽 아래에 [취소], 실행 버튼 순서입니다. 실행 버튼에는 [확인] 대신 하는 일을 적습니다. 예: [삭제], [복원] [10:4444]
- **긴 창:** 제목과 버튼은 그대로 있고 가운데만 스크롤됩니다. `ModalBody`를 쓰면 저절로 됩니다. [344:202632]

### 되돌리기 어려운 일

- 모든 삭제는 확인창을 띄웁니다. 저장하기 전의 입력칸을 빼는 [빼기]만 바로 뺍니다. [23:54374]
- 지울 대상의 이름을 회색 상자에 보여 줍니다(`common/NameList`). 세 개까지 보여 주고 나머지는 "외 n개"로 적습니다. [23:54374] [228:57042]
- 되돌릴 수 있는지 꼭 적습니다. 휴지통으로 가면 며칠 동안 복원할 수 있는지, 바로 지워지면 "되돌릴 수 없습니다."를 적습니다. 문구는 `common/restore-note`가 앱에 휴지통이 있는지 보고 골라 줍니다. [10:23363] [10:23385]
- 실행 버튼은 빨간색(`danger`)입니다.
- 브라우저의 `confirm()`과 `alert()`는 쓰지 않습니다.

메모는 휴지통을 거치지 않아 "삭제하면 되돌릴 수 없습니다."(`text.undone`)를 직접 적습니다. 휴지통에 들어가는 것은 아래 한 줄로 문구를 받습니다.

```tsx
// plugins/example-memo-plugin/ui/DeleteMemo.tsx
<Question
  busy={busy}
  cancel={text.cancel}
  confirm={text.delete}
  danger
  onClose={onClose}
  onConfirm={() => void remove()}
  title={text.deleteTitle}
>
  <NameList more={String} names={[title]} />
  <Text color="$text" typography="body" wordBreak="keep-all">
    {text.undone}
  </Text>
</Question>
```

```tsx
// packages/app/src/components/entry/DeleteEntry.tsx
const { warning } = useRestoreNote(useLocale())
```

### 개인정보 내려받기

개인정보가 든 목록은 `common/ExportDialog`로 사유를 받은 뒤 내려받고, 사유를 활동 기록에 남깁니다. 개인정보가 없는 목록은 바로 내려받습니다. [10:23443]

창을 닫으면 `signal`이 끊겨 파일이 만들어지지 않습니다.

```tsx
// plugins/members/ui/MemberList.tsx
const file = await exportMembers(conditions, reason, detail)
signal.throwIfAborted()
// …
await downloadExcel(
  `${text.title}_${todayAt(timeZone)}`,
  heads,
  rows,
  signal,
)
showToast(text.downloaded(file.members.length))
    // …
    <ExportDialog
      amount={data && !isPlaceholderData ? text.amount(total) : undefined}
      note={text.exportNote}
      onClose={() => setAsking(undefined)}
      onExport={download}
    />
```

## 알림과 안내

| 무엇을 알리나 | 쓰는 것 | 언제 사라지나 |
|---|---|---|
| 방금 누른 일의 성공 | `showToast`(`@/lib/toast`) | 5초 뒤 [10:23864] |
| 방금 누른 일의 실패 | `showToast(글, 'error')` | X를 누르거나 다른 화면으로 갈 때 [10:23794] |
| 틀린 입력 | 칸 아래의 `error` | 고치면 [10:23830] |
| 화면을 보는 동안 계속 알아야 할 것 | `common/Alert` | 까닭이 없어지면 [10:4357] |
| 화면 전체를 볼 수 없음(권한 없음, 없는 주소, 오류) | `error/ErrorPage` | [10:22861] [10:23785] |

`Alert`의 색은 급한 정도입니다. 빨강(`error`)은 이미 잘못되어 지금 해야 할 일이 있을 때, 노랑(`warning`)은 알고 있어야 손해를 막을 때, 파랑(`info`)은 참고할 때 씁니다. 색만으로 뜻을 전하지 않고 제목에 글로 적습니다.

```tsx
// plugins/redirects/ui/Redirects.tsx
  showToast(text.deleted)
} catch {
  showToast(text.deleteFailed, 'error')
}
```

```tsx
// plugins/inquiries/ui/InquirySettings.tsx
<Alert
  description={text.notify[off].text}
  title={text.notify[off].title}
  tone="warning"
/>
```

## 버튼과 배지

| 버튼 | `variant` | 쓰임 |
|---|---|---|
| 파란색 | `primary` | 화면이나 창에서 가장 중요한 일 하나 |
| 흰 바탕과 테두리 | `secondary` | 그 밖의 일 |
| 빨간색 | `danger` | 확인창에서 지우거나 되돌릴 수 없는 일 |
| 흰 바탕에 빨간 글자 | `dangerSecondary` | 편집하는 중에 지금 것을 빼는 일. 예: 이미지 빼기, 링크 빼기 |
| 글자만 | `text` | 덜 중요한 이동 |

- 높이는 보통(`md`) 40px, 작은 것(`sm`) 32px이고, 휴대폰에서는 40px과 36px입니다. 화면 아래 고정 버튼, 창의 아래 버튼, 로그인 버튼은 휴대폰에서 44px입니다. [10:3672]
- 아이콘만 있는 버튼은 `common/IconButton`이고 `aria-label`에 이름을 적습니다. [10:3720]
- 지금 누를 수 없는 버튼은 까닭을 함께 보여 줍니다(`common/OffButton`). 권한이 없어 쓸 수 없는 메뉴와 버튼은 숨깁니다. [257:67400]
- 상태는 `common/Badge`로 보여 줍니다. 고른 행이나 제목 옆처럼 바탕에 색이 있는 곳에서는 `TintedGround`로 감싸 흰 바탕과 테두리로 바꿉니다. [10:4085] [263:54938]

```tsx
// plugins/example-memo-plugin/ui/Memos.tsx
<Button
  icon={<PlusIcon aria-hidden="true" size={20} />}
  onClick={() => visit(addressOf('new'))}
>
  {text.add}
</Button>
  // …
  <IconButton
    aria-label={text.deleteOf(memo.title)}
    data-delete=""
    onClick={() => setDeleting(memo)}
  >
    <TrashIcon aria-hidden="true" size={20} />
  </IconButton>
```

```tsx
// plugins/mail/ui/MailHistory.tsx
<OffButton
  icon={<ArrowCounterClockwiseIcon aria-hidden="true" size={16} />}
  reason={reason}
>
  {text.again.label}
</OffButton>
```

## 문구

- 설명과 알림은 "~합니다", 부탁은 "~하세요"로 씁니다. 예: 저장하지 못했습니다. 잠시 뒤 다시 시도하세요.
- 오류에는 무엇이 안 됐는지와 어떻게 하면 되는지를 함께 적습니다. 오류 코드만 보여 주지 않습니다.
- 버튼과 메뉴 이름은 짧은 동작으로 씁니다. 예: 추가, 저장, 복원
- 한 가지를 한 이름으로 부릅니다. 메뉴, 제목, 버튼, 알림의 말이 같아야 합니다.
- 날짜는 2026-12-26, 시각은 14:05로 씁니다. 날짜가 줄 끝에서 끊기지 않게 `common/WholeDays`를 씁니다. `Alert`에는 이미 들어 있습니다. [280:118804]
- 이름 뒤의 조사는 글자에 따라 달라집니다. `@/lib/particles`를 쓰거나 조사가 필요 없는 문장으로 바꿉니다.
- 다른 플러그인이 있어야 맞는 말은 그 플러그인이 내놓게 합니다. 플러그인을 뺀 앱에 버튼, 문장, 링크가 남으면 안 됩니다.

두 언어를 나란히 두고, 화면에는 `useLocale()`의 것만 넘깁니다.

```ts
// plugins/example-memo-plugin/ui/memos-text.ts
const TEXT = {
  en: {
    // …
    check: (count: number) => `Check what you have entered (${count})`,
  // …
  ko: {
    // …
    check: (count: number) => `입력 내용을 확인하세요 (${count}개)`,
    // …
    total: (count: number) => `총 ${count.toLocaleString()}개`,
// …
export const memosText = (locale: Locale) => TEXT[locale]
```

아래 조각은 이름에 맞춰 조사를 붙이는 방법입니다.

```ts
// packages/app/src/components/entry/entry-text.ts
import { asObject } from '@/lib/particles'
  // …
  deleteTitle: `${asObject(noun)} 삭제할까요?`,
```

## 휴대폰

- 버튼은 누르는 범위가 44px 이상입니다. 보이는 크기가 더 작으면 누르는 범위만 넓힙니다. 입력칸은 40px입니다. [124:195697]
- 세로로 놓은 라디오는 간격 20px, 여러 줄로 놓는 작은 버튼은 높이 36px에 간격 8px입니다. [124:195697]
- 좌우 여백은 16px, 카드 안 여백도 16px입니다. [124:195697]
- 같은 종류의 카드 사이는 가로세로 8px, 내용이 다른 구역 사이는 16px입니다. [124:195685]
- 나란한 버튼은 폭을 나눠 채우고, 한 줄에 안 들어가면 위아래로 놓습니다. [340:198599] 창에서는 [취소]가 위, 주요 버튼이 아래입니다. [124:195697]
- 말풍선은 띄우지 않습니다. 꼭 알아야 할 말은 글로 보여 줍니다. [292:134503]
- 알림은 아래 고정 버튼을 가리지 않습니다. `BottomBar`와 `SelectionBar`를 쓰면 저절로 그 위에 나옵니다. [124:195696]

## 키보드와 화면 낭독기

- 마우스로 하는 모든 일을 키보드로도 할 수 있어야 합니다. 초점이 있는 곳에는 파란 테두리가 보입니다.
- 창을 열면 첫 입력칸으로, 닫으면 창을 연 버튼으로 초점이 갑니다. 되돌릴 수 없는 확인창은 휴대폰과 태블릿처럼 손가락으로 누르는 기기에서 [닫기]에 초점을 둡니다. `Modal`이 처리합니다. [212:48374] [302:183575]
- 행을 지우거나 옮기면 초점이 사라지지 않게 다음 행이나 같은 버튼으로 옮깁니다.
- 제목은 화면에 `h1` 하나, 카드와 창은 `h2`입니다.
- 아이콘은 `aria-hidden="true"`로 두고 뜻은 글이나 `aria-label`로 적습니다.
- 글자와 바탕의 명도 대비는 4.5:1 이상입니다. 공통 토큰의 글자색은 흰 카드, 화면 바탕, `$gray100`, 연한 상태 색(`$primaryBg`, `$errorBg` 등) 위에서 밝은 화면과 어두운 화면 모두 이 기준을 지킵니다. `$gray200`처럼 더 진한 바탕에는 `$text`나 `$title`만 씁니다. `$gray400` 글자는 꺼진 상태에만 씁니다.

지운 뒤에는 그 자리로 온 행의 버튼에 초점을 줍니다.

```tsx
// plugins/example-memo-plugin/ui/DeleteMemo.tsx
await client.invalidateQueries(memosQuery)
showToast(text.deleted)
onClose()
focusAt('[data-delete]', index, 'main button')
```

## 움직임

| 무엇 | 열 때 | 닫을 때 |
|---|---|---|
| 창 | 200ms | 160ms |
| 서랍, 아래 시트 | 240ms | 200ms |
| 메뉴 | 150ms | 150ms |
| 고르는 목록 | 200ms | 150ms |
| 나란한 칸의 흰 칸 | 200ms | 200ms |
| 스위치로 접는 칸 | 200ms | 200ms |
| 알림 | 200ms | 바로 |

공통 컴포넌트에 들어 있습니다. 새로 만들 때는 움직임을 줄이도록 설정한 사람에게 이동과 크기 변화를 보여 주지 않습니다(`_motionReduce`). [212:48364] [212:48379]

## 다 만들고 확인할 것

- [ ] 360 · 600 · 768 · 1024 · 1280 · 1440px에서 가로로 넘치거나 겹치거나 잘리는 곳이 없다. 영어는 320px도 본다.
- [ ] 밝은 화면과 어두운 화면에서 모두 읽힌다.
- [ ] 목록이 비었을 때, 조건에 맞는 것이 없을 때, 불러오지 못했을 때가 서로 다르게 보인다.
- [ ] 빈칸과 틀린 값으로 저장하면 그 칸 아래에 까닭이 나오고 초점이 간다.
- [ ] 연결을 끊고 저장하면 입력이 남고, 다시 연결해 누르면 하나만 저장된다.
- [ ] 바꾼 뒤 메뉴, 뒤로 가기, 새로고침으로 나가려 하면 묻는다.
- [ ] 저장하거나 지운 뒤 뒤로 가면 편집 화면이 아니라 목록이 나온다.
- [ ] Tab과 Enter, Esc만으로 등록하고 지울 수 있다.
- [ ] 일반 관리자로 들어가면 권한이 없는 메뉴와 버튼이 보이지 않는다.
- [ ] 이 플러그인을 뺀 앱을 조립해도 다른 화면에 버튼이나 문장이 남지 않는다.

[383:138848]: https://www.figma.com/design/xWudKBzW2M667QekN3bSii/?node-id=383-138848
[126:210862]: https://www.figma.com/design/xWudKBzW2M667QekN3bSii/?node-id=126-210862
[126:210861]: https://www.figma.com/design/xWudKBzW2M667QekN3bSii/?node-id=126-210861
[124:195694]: https://www.figma.com/design/xWudKBzW2M667QekN3bSii/?node-id=124-195694
[124:195685]: https://www.figma.com/design/xWudKBzW2M667QekN3bSii/?node-id=124-195685
[212:48380]: https://www.figma.com/design/xWudKBzW2M667QekN3bSii/?node-id=212-48380
[212:48389]: https://www.figma.com/design/xWudKBzW2M667QekN3bSii/?node-id=212-48389
[126:210858]: https://www.figma.com/design/xWudKBzW2M667QekN3bSii/?node-id=126-210858
[10:23696]: https://www.figma.com/design/xWudKBzW2M667QekN3bSii/?node-id=10-23696
[212:48499]: https://www.figma.com/design/xWudKBzW2M667QekN3bSii/?node-id=212-48499
[10:8626]: https://www.figma.com/design/xWudKBzW2M667QekN3bSii/?node-id=10-8626
[10:28342]: https://www.figma.com/design/xWudKBzW2M667QekN3bSii/?node-id=10-28342
[127:211968]: https://www.figma.com/design/xWudKBzW2M667QekN3bSii/?node-id=127-211968
[10:9131]: https://www.figma.com/design/xWudKBzW2M667QekN3bSii/?node-id=10-9131
[238:67476]: https://www.figma.com/design/xWudKBzW2M667QekN3bSii/?node-id=238-67476
[10:23733]: https://www.figma.com/design/xWudKBzW2M667QekN3bSii/?node-id=10-23733
[10:23746]: https://www.figma.com/design/xWudKBzW2M667QekN3bSii/?node-id=10-23746
[10:23759]: https://www.figma.com/design/xWudKBzW2M667QekN3bSii/?node-id=10-23759
[10:23772]: https://www.figma.com/design/xWudKBzW2M667QekN3bSii/?node-id=10-23772
[10:39384]: https://www.figma.com/design/xWudKBzW2M667QekN3bSii/?node-id=10-39384
[10:30650]: https://www.figma.com/design/xWudKBzW2M667QekN3bSii/?node-id=10-30650
[10:11695]: https://www.figma.com/design/xWudKBzW2M667QekN3bSii/?node-id=10-11695
[10:3822]: https://www.figma.com/design/xWudKBzW2M667QekN3bSii/?node-id=10-3822
[10:3950]: https://www.figma.com/design/xWudKBzW2M667QekN3bSii/?node-id=10-3950
[10:3928]: https://www.figma.com/design/xWudKBzW2M667QekN3bSii/?node-id=10-3928
[10:4033]: https://www.figma.com/design/xWudKBzW2M667QekN3bSii/?node-id=10-4033
[10:4069]: https://www.figma.com/design/xWudKBzW2M667QekN3bSii/?node-id=10-4069
[10:4000]: https://www.figma.com/design/xWudKBzW2M667QekN3bSii/?node-id=10-4000
[10:23864]: https://www.figma.com/design/xWudKBzW2M667QekN3bSii/?node-id=10-23864
[10:23794]: https://www.figma.com/design/xWudKBzW2M667QekN3bSii/?node-id=10-23794
[10:23830]: https://www.figma.com/design/xWudKBzW2M667QekN3bSii/?node-id=10-23830
[10:4357]: https://www.figma.com/design/xWudKBzW2M667QekN3bSii/?node-id=10-4357
[10:22861]: https://www.figma.com/design/xWudKBzW2M667QekN3bSii/?node-id=10-22861
[10:23785]: https://www.figma.com/design/xWudKBzW2M667QekN3bSii/?node-id=10-23785
[126:210864]: https://www.figma.com/design/xWudKBzW2M667QekN3bSii/?node-id=126-210864
[124:195692]: https://www.figma.com/design/xWudKBzW2M667QekN3bSii/?node-id=124-195692
[224:53494]: https://www.figma.com/design/xWudKBzW2M667QekN3bSii/?node-id=224-53494
[325:189845]: https://www.figma.com/design/xWudKBzW2M667QekN3bSii/?node-id=325-189845
[124:195690]: https://www.figma.com/design/xWudKBzW2M667QekN3bSii/?node-id=124-195690
[124:195691]: https://www.figma.com/design/xWudKBzW2M667QekN3bSii/?node-id=124-195691
[10:34856]: https://www.figma.com/design/xWudKBzW2M667QekN3bSii/?node-id=10-34856
[10:33731]: https://www.figma.com/design/xWudKBzW2M667QekN3bSii/?node-id=10-33731
[212:48391]: https://www.figma.com/design/xWudKBzW2M667QekN3bSii/?node-id=212-48391
[10:23617]: https://www.figma.com/design/xWudKBzW2M667QekN3bSii/?node-id=10-23617
[294:179204]: https://www.figma.com/design/xWudKBzW2M667QekN3bSii/?node-id=294-179204
[292:171268]: https://www.figma.com/design/xWudKBzW2M667QekN3bSii/?node-id=292-171268
[10:15399]: https://www.figma.com/design/xWudKBzW2M667QekN3bSii/?node-id=10-15399
[10:13351]: https://www.figma.com/design/xWudKBzW2M667QekN3bSii/?node-id=10-13351
[212:48390]: https://www.figma.com/design/xWudKBzW2M667QekN3bSii/?node-id=212-48390
[10:23644]: https://www.figma.com/design/xWudKBzW2M667QekN3bSii/?node-id=10-23644
[10:4182]: https://www.figma.com/design/xWudKBzW2M667QekN3bSii/?node-id=10-4182
[10:4389]: https://www.figma.com/design/xWudKBzW2M667QekN3bSii/?node-id=10-4389
[36:27931]: https://www.figma.com/design/xWudKBzW2M667QekN3bSii/?node-id=36-27931
[54:31276]: https://www.figma.com/design/xWudKBzW2M667QekN3bSii/?node-id=54-31276
[10:23796]: https://www.figma.com/design/xWudKBzW2M667QekN3bSii/?node-id=10-23796
[10:23407]: https://www.figma.com/design/xWudKBzW2M667QekN3bSii/?node-id=10-23407
[56:39268]: https://www.figma.com/design/xWudKBzW2M667QekN3bSii/?node-id=56-39268
[225:56042]: https://www.figma.com/design/xWudKBzW2M667QekN3bSii/?node-id=225-56042
[225:56084]: https://www.figma.com/design/xWudKBzW2M667QekN3bSii/?node-id=225-56084
[10:40302]: https://www.figma.com/design/xWudKBzW2M667QekN3bSii/?node-id=10-40302
[238:63634]: https://www.figma.com/design/xWudKBzW2M667QekN3bSii/?node-id=238-63634
[212:48378]: https://www.figma.com/design/xWudKBzW2M667QekN3bSii/?node-id=212-48378
[10:4444]: https://www.figma.com/design/xWudKBzW2M667QekN3bSii/?node-id=10-4444
[344:202632]: https://www.figma.com/design/xWudKBzW2M667QekN3bSii/?node-id=344-202632
[23:54374]: https://www.figma.com/design/xWudKBzW2M667QekN3bSii/?node-id=23-54374
[228:57042]: https://www.figma.com/design/xWudKBzW2M667QekN3bSii/?node-id=228-57042
[10:23363]: https://www.figma.com/design/xWudKBzW2M667QekN3bSii/?node-id=10-23363
[10:23385]: https://www.figma.com/design/xWudKBzW2M667QekN3bSii/?node-id=10-23385
[10:23443]: https://www.figma.com/design/xWudKBzW2M667QekN3bSii/?node-id=10-23443
[10:3672]: https://www.figma.com/design/xWudKBzW2M667QekN3bSii/?node-id=10-3672
[10:3720]: https://www.figma.com/design/xWudKBzW2M667QekN3bSii/?node-id=10-3720
[257:67400]: https://www.figma.com/design/xWudKBzW2M667QekN3bSii/?node-id=257-67400
[10:4085]: https://www.figma.com/design/xWudKBzW2M667QekN3bSii/?node-id=10-4085
[263:54938]: https://www.figma.com/design/xWudKBzW2M667QekN3bSii/?node-id=263-54938
[280:118804]: https://www.figma.com/design/xWudKBzW2M667QekN3bSii/?node-id=280-118804
[124:195697]: https://www.figma.com/design/xWudKBzW2M667QekN3bSii/?node-id=124-195697
[340:198599]: https://www.figma.com/design/xWudKBzW2M667QekN3bSii/?node-id=340-198599
[292:134503]: https://www.figma.com/design/xWudKBzW2M667QekN3bSii/?node-id=292-134503
[124:195696]: https://www.figma.com/design/xWudKBzW2M667QekN3bSii/?node-id=124-195696
[212:48374]: https://www.figma.com/design/xWudKBzW2M667QekN3bSii/?node-id=212-48374
[302:183575]: https://www.figma.com/design/xWudKBzW2M667QekN3bSii/?node-id=302-183575
[212:48364]: https://www.figma.com/design/xWudKBzW2M667QekN3bSii/?node-id=212-48364
[212:48379]: https://www.figma.com/design/xWudKBzW2M667QekN3bSii/?node-id=212-48379
