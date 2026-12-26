# 공개 API

고객사 사이트가 열린 CMS의 내용을 가져가고, 방문자의 폼 응답과 문의, 회원 가입을 보내는 방법입니다. 방문자용 사이트를 만드는
개발자가 읽습니다. 관리자 화면이 쓰는 API는 여기에 없습니다. 예고 없이 바뀔 수 있으니 사이트에서 부르지 마세요.

- [먼저 알아 둘 것](#먼저-알아-둘-것)
- [모든 주소](#모든-주소)
- [사이트 정보](#사이트-정보)
- [페이지](#페이지)
- [게시판](#게시판)
- [FAQ](#faq)
- [배너](#배너)
- [팝업](#팝업)
- [약관](#약관)
- [이미지와 파일](#이미지와-파일)
- [폼](#폼)
- [1:1 문의](#11-문의)
- [회원](#회원)
- [간편 가입](#간편-가입)
- [바뀐 것을 아는 방법](#바뀐-것을-아는-방법)
- [사이트를 열기 전에](#사이트를-열기-전에)

## 먼저 알아 둘 것

### 부르는 방법

- **주소:** 열린 CMS 서버의 주소 뒤에 `/api/…`를 붙입니다. 이 글의 예는 `https://admin.example.com`에 설치했다고 봅니다.
- **로그인:** 필요 없습니다. 회원의 정보를 다루는 주소만 [회원의 토큰](#로그인-상태)을 받습니다.
- **어디서든 부를 수 있습니다.** 사이트의 서버에서도, 방문자의 브라우저에서도 됩니다(CORS가 열려 있습니다). 관리자 서버를 사내망에
  두었으면 사이트의 서버에서 부릅니다.
- **붙인 플러그인의 주소만 있습니다.** 붙이지 않은 기능의 주소는 `404`이고, 답도 JSON이 아닙니다.
- 답에 칸이 더 생길 수 있습니다. 모르는 칸은 무시하게 만드세요.

```js
const cms = 'https://admin.example.com'
const response = await fetch(`${cms}/api/faq/public?locale=ko`)
const { categories, questions } = await response.json()
```

### 보이는 것만 나갑니다

게시 중이고 게시 기간 안인 것만 줍니다. 초안, 예약, 기간이 끝난 것, 게시를 내린 것은 없는 것과 똑같이 `404`이거나 목록에서 빠집니다.
약관만 예외로, 시행 예정인 버전을 미리 줍니다.

### 언어

`locale`에 `ko`, `en`처럼 언어 코드를 적습니다. 적지 않으면 사이트의 기본 언어입니다. 관리자가 '번역 완료'로 표시했고 공개된 언어만
그 언어로 나갑니다. 번역이 없으면 관리자가 정한 **번역이 없을 때**를 따릅니다.

- **기본 언어로 보여 줌:** 기본 언어의 글이 옵니다. `translated`가 `false`이고, `locale`은 실제로 온 글의 언어입니다. 화면의
  `lang` 속성에는 `locale`을 쓰세요.
- **비어 있는 것으로 보냄:** 목록에서는 빠집니다. 하나를 물으면 제목과 내용이 비어서 옵니다.

### 목록

게시글처럼 많은 것은 쪽으로 나눠 줍니다. `page`는 1부터, `pageSize`는 20이 기본이고 100까지입니다. 답의 `total`이 전체 개수입니다. 배너,
팝업, FAQ, 약관은 한 번에 모두 줍니다.

### 본문과 이미지

- **본문**은 `html`에 들어 있습니다. 관리자 편집기의 서식만 남기고 걸러 낸 HTML이라 그대로 화면에 넣어도 됩니다. 제목은 `<h2>`부터
  시작합니다.
- **새 창 링크:** 본문 안의 `target="_blank"` 링크는 새 창으로 열린다고 화면낭독기에도 알려 주세요. 열린 CMS는 표시를 붙이지 않습니다.
- **이미지**는 `media:<ID>`로 적혀 있습니다. 본문 안의 이미지도 같습니다. 화면에 넣기 전에 [파일 주소](#이미지와-파일)로 바꾸세요.

```js
const fileOf = (reference) => `${cms}/api/media/file?reference=${reference}`
const shown = html.replace(/(["'])media:([0-9a-f]+)\1/g, (_, quote, id) => `${quote}${fileOf(`media:${id}`)}${quote}`)
```

### 시각과 날짜

`publishedAt` 같은 시각은 `2026-12-26T18:24:31.644306+00:00`처럼 세계 표준시로 옵니다. 사이트의 시간대로 바꿔 보여 주세요. 시간대는
[사이트 정보](#사이트-정보)의 `timeZone`에 있습니다. `effectiveOn`처럼 날짜만 있는 것은 이미 사이트의 시간대로 센 날짜입니다.

### 오류

```json
{ "error": "This content has a new slug", "code": "MOVED", "movedTo": "intro" }
```

**`code`를 보고 나누세요.** `error`는 개발자가 읽는 영어 설명이라 바뀔 수 있습니다. 방문자에게는 사이트의 말로 알려 줍니다.

| 상태 | `code` | 뜻과 할 일 |
|---|---|---|
| 400 | `BAD_REQUEST` | 보낸 값이 맞지 않습니다. |
| 400 | `INVALID_FIELDS` | 고칠 칸이 있습니다. `problems`에 칸마다 까닭이 있습니다. |
| 401 | `SIGNED_OUT` | 회원의 로그인이 끝났습니다. |
| 401 | `WRONG_PASSWORD` 등 | 비밀번호나 본인 확인이 틀렸습니다. 로그인은 그대로이니 토큰을 지우지 마세요. |
| 403 | `SIGN_UP_OFF` 등 | 꺼 둔 기능입니다. |
| 404 | `NOT_FOUND` | 없거나 방문자에게 보이지 않습니다. |
| 409 | `ALREADY_MEMBER` 등 | 이미 있는 것과 겹칩니다. [간편 가입](#간편-가입)에서 만납니다. |
| 410 | `MOVED` | 주소가 바뀌었습니다. `movedTo`로 방문자를 보내세요. |
| 413 | `PAYLOAD_TOO_LARGE` | 파일이 너무 큽니다. |
| 422 | 없음 | JSON의 모양이 틀렸습니다. 답은 JSON이 아닌 글입니다. 개발할 때만 만납니다. |
| 429 | `TOO_MANY_ATTEMPTS`, `LOCKED` | 횟수를 넘었습니다. 쓰던 글을 지우지 말고, 잠시 뒤 다시 하라고 알려 주세요. |
| 503 | `RESTORING` | 관리자가 백업으로 되돌리는 중입니다. 몇 분 뒤에 다시 됩니다. |

`problems`의 까닭은 이렇습니다.

| 까닭 | 뜻 |
|---|---|
| `missing` | 비어 있거나 동의하지 않았습니다 |
| `format` | 형식이 맞지 않습니다 |
| `tooShort`, `tooLong` | 너무 짧거나 깁니다 |
| `obvious` | 누구나 맞힐 수 있는 비밀번호입니다 |
| `sameAsAccount` | 비밀번호가 아이디나 이메일과 같습니다 |
| `taken` | 이미 쓰는 아이디나 이메일입니다 |
| `outdated` | 그사이 약관이 바뀌었습니다 |

### 두 번 보내지 않게 하기

폼과 문의를 보낼 때 `Idempotency-Key`를 붙이세요. 저장은 됐는데 답만 끊겼을 때, 같은 번호로 다시 보내면 하나로 셉니다. 내용이 다르면
번호가 같아도 새것으로 받습니다.

- 방문자가 **폼을 열 때마다** 새 번호를 만들고, 다시 보낼 때는 같은 번호를 씁니다.
- 글자, 숫자, 하이픈으로 16~64자입니다. `crypto.randomUUID()`면 됩니다. 7일 동안 기억합니다.

## 모든 주소

'(토큰)'은 회원의 토큰이 필요한 주소입니다.

| 기능 | 주소 | 하는 일 |
|---|---|---|
| [사이트 정보](#사이트-정보) | `GET /api/site/public` | 이름, 바닥글, 언어, 시간대 |
|  | `GET /api/site/logo` | 로고 이미지 |
| [페이지](#페이지) | `GET /api/content/pages/published` | 페이지 하나 |
| [게시판](#게시판) | `GET /api/boards/public` | 게시판과 분류 |
|  | `GET /api/boards/public/posts` | 글 목록과 검색 |
|  | `GET /api/boards/public/post` | 글 하나 |
|  | `GET /api/boards/public/file` | 첨부 파일 |
| [FAQ](#faq) | `GET /api/faq/public` | 분류와 질문 |
| [배너](#배너) | `GET /api/banners/public` | 한 위치의 배너 |
| [팝업](#팝업) | `GET /api/popups/public` | 팝업과 보여 주는 방식 |
| [약관](#약관) | `GET /api/policies/public` | 약관 목록 |
|  | `GET /api/policies/public/policy` | 약관 하나 |
| [이미지와 파일](#이미지와-파일) | `GET /api/media/file` | 이미지와 문서 |
| [폼](#폼) | `GET /api/forms/public` | 폼의 칸 |
|  | `POST /api/forms/submit` | 응답 보내기 |
|  | `POST /api/forms/submit-files` | 파일과 함께 보내기 |
| [1:1 문의](#11-문의) | `GET /api/inquiries/public` | 동의 문구 |
|  | `POST /api/inquiries/public/submit` | 문의 보내기 |
|  | `POST /api/inquiries/public/submit-files` | 파일과 함께 보내기 |
|  | `GET /api/inquiries/public/mine` | 내 문의와 답변 (토큰) |
| [회원](#회원) | `GET /api/members/public` | 가입할 때 물을 것 |
|  | `POST /api/members/public/join` | 가입 |
|  | `POST /api/members/public/sign-in` | 로그인 |
|  | `POST /api/members/public/sign-out` | 로그아웃 (토큰) |
|  | `GET /api/members/public/me` | 내 정보 (토큰) |
|  | `PATCH /api/members/public/me` | 이름, 전화, 언어 바꾸기 (토큰) |
|  | `POST /api/members/public/consents` | 약관 동의와 거두기 (토큰) |
|  | `POST /api/members/public/email` | 이메일 바꾸기 (토큰) |
|  | `POST /api/members/public/password` | 비밀번호 바꾸기 (토큰) |
|  | `POST /api/members/public/forgot` | 재설정 메일 보내기 |
|  | `POST /api/members/public/reset` | 새 비밀번호 저장 |
|  | `POST /api/members/public/leave` | 탈퇴 (토큰) |
| [간편 가입](#간편-가입) | `POST /api/members/public/social/start` | 업체로 보낼 주소 |
|  | `POST /api/members/public/social/finish` | 돌아온 뒤 마치기 |
|  | `POST /api/members/public/social/disconnect` | 연결 끊기 (토큰) |

## 사이트 정보

사이트의 이름, 바닥글, 검색엔진용 글을 줍니다. 플러그인은 `site`입니다.

```http
GET /api/site/public?locale=en
```

```json
{
  "name": "Hanbit Foundation",
  "names": { "en": "Hanbit Foundation", "ko": "한빛문화재단" },
  "adminName": "",
  "defaultLocale": "ko",
  "languages": [{ "code": "en", "public": true }],
  "timeZone": "Asia/Seoul",
  "logoLight": { "url": "/api/site/logo?id=5f9b10a7…", "width": 240, "height": 48 },
  "logoDark": null,
  "locale": "en",
  "info": {
    "organization": "재단법인 한빛문화재단",
    "representative": "김하늘",
    "registrationNumber": "123-82-12345",
    "address": "서울특별시 종로구 종로 12",
    "phone": "02-123-4567",
    "fax": "",
    "email": "help@example.org",
    "copyright": "© 한빛문화재단",
    "note": "평일 9시~18시\n주말 휴무"
  },
  "search": { "title": "Hanbit Foundation", "description": "" }
}
```

- **빈 값:** 그 언어로 쓰지 않은 칸은 기본 언어의 글로 채웁니다. 기본 언어도 비었으면 빈 글자로 오니, 그 줄을 숨기세요.
  `search.title`만은 비지 않습니다. 쓴 제목이 없으면 사이트 이름이 옵니다.
- **`languages`:** 기본 언어 말고 방문자가 고를 수 있는 언어입니다. 언어 메뉴를 이것으로 만드세요.
- **`info.note`:** 여러 줄일 수 있는 글입니다. HTML이 아닙니다.
- **`info.phone`:** `02-123-4567~8`처럼 사람이 쓴 그대로입니다.
- **`search`:** 제목과 설명을 따로 쓰지 않은 화면의 `<title>`과 설명에 씁니다.
- **`logoLight`, `logoDark`:** 관리자 화면의 로고입니다. 밝은 배경과 어두운 배경용이고, 없으면 `null`입니다. 이미지는 `url`의
  `/api/site/logo`가 줍니다. `adminName`은 관리자 화면의 이름이니 사이트에서는 쓰지 않습니다.

바뀌어도 웹훅이 오지 않습니다. 담아 두고 쓰면 몇 분마다 다시 읽으세요.

## 페이지

소개, 오시는 길 같은 페이지 하나를 주소 이름으로 줍니다. 플러그인은 `content`입니다. 페이지의 목록은 주지 않으니, 메뉴는 사이트에서
정합니다.

```http
GET /api/content/pages/published?slug=about&locale=ko
```

```json
{
  "title": "재단 소개",
  "slug": "about",
  "fields": {
    "excerpt": "한빛문화재단을 소개합니다.",
    "body": { "html": "<p>시민과 함께하는 문화재단입니다.</p>" },
    "heroImage": "media:453c0e01…",
    "heroAlt": "앞마당에서 열린 축제"
  },
  "publishedAt": "2026-12-26T18:23:39.311183+00:00",
  "updatedAt": "2026-12-26T18:23:39.311515+00:00",
  "locale": "ko",
  "translated": true
}
```

- **`heroImage`:** 대표 이미지입니다. 없으면 `null`입니다. `heroAlt`는 대체 텍스트입니다.
- **`excerpt`:** 요약입니다. 검색엔진용 설명으로 쓰기 좋습니다.
- **주소가 바뀐 페이지:** 관리자가 옛 주소를 남겨 두었으면 `410`과 `movedTo`가 옵니다. 방문자를 새 주소로 보내세요(301).

## 게시판

공개된 게시판과 글을 줍니다. 플러그인은 `boards`입니다.

### 게시판 목록

```http
GET /api/boards/public?locale=ko
```

```json
{
  "boards": [
    { "slug": "notice", "name": "공지사항", "categories": [{ "id": "60355a53…", "name": "행사" }] }
  ]
}
```

관리자가 정한 순서입니다. 분류를 쓰지 않는 게시판은 `categories`가 비어 있습니다.

### 글 목록

```http
GET /api/boards/public/posts?board=notice&page=1&pageSize=20
```

| 값 | 뜻 |
|---|---|
| `board` | **꼭 필요합니다.** 게시판의 주소 이름 |
| `category` | 분류의 `id` |
| `search` | 찾을 말. 2~200자 |
| `locale`, `page`, `pageSize` | [언어](#언어)와 [목록](#목록) |

```json
{
  "posts": [
    {
      "number": 2,
      "title": "2026 시민 문화 축제 참가 안내",
      "category": { "id": "60355a53…", "name": "행사" },
      "pinned": true,
      "heroImage": "media:5f9b10a7…",
      "heroAlt": "앞마당에서 열린 축제",
      "publishedAt": "2026-12-26T18:24:31.644306+00:00",
      "updatedAt": "2026-12-26T18:24:31.646439+00:00",
      "locale": "ko",
      "translated": true
    }
  ],
  "total": 3,
  "page": 1,
  "pageSize": 20
}
```

- **순서:** 상단 고정한 글(`pinned`)이 먼저이고, 그다음은 최신순입니다.
- **검색:** 적은 말이 모두 제목이나 내용에 있는 글을 찾습니다. 이때는 고정과 관계없이 최신순입니다. 한 글자는 `400`이고, 비우면 검색하지
  않은 목록입니다.
- **게시판의 주소 이름이 바뀌었으면** `410`과 `movedTo`가 옵니다.

### 글 하나

```http
GET /api/boards/public/post?number=2&locale=ko
```

```json
{
  "number": 2,
  "board": "notice",
  "title": "2026 시민 문화 축제 참가 안내",
  "fields": {
    "body": { "html": "<p>시민 문화 축제에 초대합니다.</p>" },
    "heroImage": "media:5f9b10a7…",
    "heroAlt": "앞마당에서 열린 축제"
  },
  "category": { "id": "60355a53…", "name": "행사" },
  "pinned": true,
  "attachments": [
    {
      "name": "참가 신청서.pdf",
      "mimeType": "application/pdf",
      "sizeBytes": 48213,
      "url": "/api/boards/public/file?id=d511344b…"
    }
  ],
  "previous": { "number": 1, "title": "겨울 휴관 안내" },
  "next": { "number": 3, "title": "자원봉사자 모집" },
  "publishedAt": "2026-12-26T18:24:31.644306+00:00",
  "updatedAt": "2026-12-26T18:24:31.646439+00:00",
  "locale": "ko",
  "translated": true
}
```

- **`number`는 바뀌지 않습니다.** 사이트의 글 주소에 이것을 쓰세요. 게시판의 주소 이름이 바뀌어도 같고, 지운 글의 번호를 다시 쓰지
  않습니다.
- **`previous`, `next`:** 같은 게시판에서 바로 앞과 바로 뒤에 게시된 글입니다. 없으면 `null`입니다.
- **`attachments`:** `url` 앞에 서버의 주소를 붙이면 내려받습니다. 글이 보이지 않게 되면 이 주소도 `404`입니다.

## FAQ

분류와 공개된 질문을 한 번에 모두 줍니다. 플러그인은 `faq`입니다.

```http
GET /api/faq/public?locale=ko
```

```json
{
  "categories": [{ "id": "e8dfa663…", "name": "이용 안내" }],
  "questions": [
    {
      "id": "89aad7ed…",
      "categoryId": "e8dfa663…",
      "question": "관람료가 있나요?",
      "answer": { "html": "<p>상설 전시는 무료입니다.</p>" },
      "locale": "ko",
      "translated": true
    }
  ]
}
```

- 둘 다 관리자가 정한 순서입니다. 분류가 없는 질문은 `categoryId`가 `null`이고 맨 뒤에 옵니다.
- 질문이 없는 분류도 옵니다. 숨길지는 사이트에서 정합니다.
- 검색 주소는 없습니다. 모두 받아 두고 사이트에서 찾으세요.

## 배너

한 위치에 지금 보여 줄 배너를 순서대로 줍니다. 플러그인은 `banners`입니다.

```http
GET /api/banners/public?position=main-top&locale=ko
```

```json
{
  "banners": [
    {
      "id": "977877b8…",
      "image": "media:453c0e01…",
      "mobileImage": null,
      "alt": "시민 문화 축제, 11월 8~9일",
      "link": "/news/festival-2026",
      "newWindow": false,
      "locale": "ko",
      "translated": true
    }
  ]
}
```

- **`position`:** 위치의 주소 이름입니다. 관리자의 **배너 위치 설정**에 있고, 만든 뒤에는 바뀌지 않습니다. 없는 위치는 `404`, 배너가 없는
  위치는 빈 목록입니다.
- **`image`, `mobileImage`:** PC와 휴대폰용입니다. 하나만 있으면 두 화면에 모두 쓰고, 가운데를 기준으로 잘라 보여 주세요.
- **`link`:** 빈 글자면 누를 수 없는 배너입니다. `newWindow`가 `true`면 새 창으로 열린다고 화면낭독기에도 알려 주세요.
- 노출 기간은 사이트 시간대의 날짜로 셉니다. 첫날 0시부터 마지막 날이 끝날 때까지입니다.

## 팝업

지금 보여 줄 팝업과 보여 주는 방식을 줍니다. 플러그인은 `popups`입니다.

```http
GET /api/popups/public?locale=ko
```

```json
{
  "display": { "atOnce": 1, "autoAdvance": true, "seconds": 5 },
  "popups": [
    {
      "id": "910f9ae4…",
      "title": "월요일 휴관 안내",
      "kind": "text",
      "body": { "html": "<p>월요일은 쉽니다.</p>" },
      "image": null,
      "alt": "",
      "link": "",
      "newWindow": false,
      "locale": "ko",
      "translated": true
    }
  ]
}
```

- **`kind`:** `text`면 `body`를, `image`면 `image`를 보여 줍니다. 같은 팝업도 언어마다 다를 수 있습니다.
- **`display`:** 모든 팝업에 함께 적용합니다. `atOnce`는 PC에서 한 번에 보여 줄 개수(1 또는 3)입니다. 휴대폰에서는 늘 하나입니다.
  `autoAdvance`가 `true`면 `seconds`초마다 다음으로 넘깁니다.
- **'오늘 하루 안 보기'와 닫기**는 팝업마다가 아니라 묶음에 한 번만 붙입니다.
- 저절로 넘어가면 멈추는 버튼을 두고, 기기에서 움직임을 줄이라고 정한 방문자에게는 넘기지 마세요.

방식(`display`)만 바뀐 것은 웹훅으로 알리지 않습니다. 몇 분마다 다시 읽으세요.

## 약관

이용약관과 개인정보처리방침의 시행 중인 버전, 지난 버전, 다음 버전을 줍니다. 플러그인은 `policies`입니다.

### 약관 목록

```http
GET /api/policies/public?locale=ko
```

```json
{
  "policies": [
    {
      "slug": "terms",
      "name": "이용약관",
      "current": { "version": 1, "effectiveOn": "2026-01-01", "endedOn": null },
      "next": { "version": 2, "effectiveOn": "2027-02-01", "endedOn": null }
    }
  ]
}
```

시행일을 정한 버전이 하나도 없는 약관은 나오지 않습니다. 첫 버전이 시행 예정이면 `current`가 `null`입니다.

### 약관 하나

```http
GET /api/policies/public/policy?slug=terms&locale=ko
```

```json
{
  "slug": "terms",
  "name": "이용약관",
  "version": 1,
  "status": "inForce",
  "effectiveOn": "2026-01-01",
  "endedOn": null,
  "body": { "html": "<h2>제1조 (목적)</h2><p>이 약관은 …</p>" },
  "locale": "ko",
  "translated": true,
  "next": { "version": 2, "effectiveOn": "2027-02-01", "endedOn": null },
  "versions": [{ "version": 1, "effectiveOn": "2026-01-01", "endedOn": null }]
}
```

- **`version`을 붙이면** 지난 버전이나 다음 버전을 줍니다(예: `&version=2`). 붙이지 않으면 시행 중인 버전이고, 아직 없으면 `404`입니다.
- **`status`:** `inForce`(시행 중), `past`(지남), `planned`(시행 예정)입니다.
- **`versions`:** 지금까지 시행된 버전입니다. '이전 약관 보기'를 만들 때 씁니다.
- **`next`:** 바뀔 약관을 시행 전에 미리 알릴 때 씁니다.
- 시행된 약관의 주소 이름(`slug`)은 바뀌지 않습니다.

## 이미지와 파일

콘텐츠의 `media:<ID>`를 파일로 줍니다. 플러그인은 `media`입니다.

```http
GET /api/media/file?reference=media:453c0e010464135c2cc8e71031ce7d78
```

- `<img src>`에 그대로 넣어도 됩니다. 브라우저는 받은 파일을 담아 두고, 보여 줄 때마다 바뀌었는지만 묻습니다.
- 관리자가 파일을 지우면 `404`입니다.
- **미디어 플러그인을 뺀 앱**에서는 대표 이미지와 본문 이미지를 빼고 주고, 이미지 팝업은 통째로 뺍니다.

## 폼

관리자가 만든 폼의 칸을 받아 화면을 그리고, 방문자의 응답을 보냅니다. 플러그인은 `forms`입니다.

### 폼 읽기

```http
GET /api/forms/public?id=2336913dcfaf5ee6dcfb8d8ce0887ec8&locale=ko
```

`id`는 관리자의 폼 화면에 있습니다. 없거나 꺼 둔 폼은 `404`입니다.

```json
{
  "id": "2336913dcfaf5ee6dcfb8d8ce0887ec8",
  "name": "강좌 신청",
  "description": "봄 강좌를 신청합니다.",
  "fields": [
    {
      "id": "email",
      "label": "이메일",
      "kind": "email",
      "required": true,
      "options": [],
      "placeholder": null,
      "details": null,
      "maxFiles": null
    },
    {
      "id": "agree",
      "label": "개인정보 수집·이용에 동의합니다.",
      "kind": "consent",
      "required": true,
      "options": [],
      "placeholder": null,
      "details": "강좌 신청을 처리하려고 이름과 이메일을 받아 1년 동안 보관합니다. …",
      "maxFiles": null
    }
  ],
  "successMessage": "신청을 받았습니다."
}
```

| `kind` | 화면 | 보낼 값 |
|---|---|---|
| `text`, `textarea` | 짧은 글(500자), 긴 글(5,000자) | 글 |
| `email`, `phone` | 이메일, 전화 | 글 |
| `number` | 숫자 | 숫자 |
| `date` | 날짜 | `"2026-12-27"` |
| `select` | `options`에서 하나 | 고른 글 |
| `multiselect` | `options`에서 여럿 | 고른 글의 배열 |
| `consent`, `checkbox` | 동의, 체크 | `true` |
| `file` | 파일. `maxFiles`개까지 | 값이 아니라 [파일로](#파일과-함께-보내기) |

**동의 칸(`consent`)은 `details`를 꼭 함께 보여 주세요.** 무엇을 왜 얼마나 보관하는지 적은 글입니다. 여러 줄일 수 있습니다.

### 응답 보내기

```http
POST /api/forms/submit
Idempotency-Key: 7b0c2f4e-5d61-4a0e-9c55-1f2e3d4c5b6a

{
  "formId": "2336913dcfaf5ee6dcfb8d8ce0887ec8",
  "values": { "email": "sky@example.com", "agree": true },
  "locale": "ko"
}
```

```json
{ "submissionId": "9303a8e0ddbdda1d1b502ebc61d40bd3", "successMessage": "신청을 받았습니다." }
```

- `values`의 이름은 칸의 `id`입니다. 폼에 없는 칸을 보내면 `400`입니다.
- 값이 틀리면 `400 BAD_REQUEST`이고 칸마다 까닭을 나눠 주지는 않습니다. **보내기 전에 사이트에서 먼저 확인하세요.**
- 폼마다 정한 시간당 개수를 넘으면 `429`입니다. 방문자마다 막지는 않으니, 스팸이 걱정되면 앞의 프록시에서 막거나 사이트에 확인
  절차를 두세요.

### 파일과 함께 보내기

```http
POST /api/forms/submit-files
```

`multipart/form-data`로 보냅니다. 첫 조각은 `response`이고 위의 JSON을 그대로 넣습니다. 그 뒤로 파일을 칸의 `id`를 이름으로 붙입니다.

```js
const body = new FormData()
body.append('response', JSON.stringify({ formId, values }))
for (const file of input.files) body.append('paper', file)
await fetch(`${cms}/api/forms/submit-files`, { method: 'POST', headers: { 'Idempotency-Key': key }, body })
```

- 파일은 하나에 10MB, 응답 하나에 20MB까지입니다. 형식은 미디어와 같고(JPG, PNG, GIF, WebP, PDF, HWP, HWPX, DOCX, XLSX, PPTX), 이름이 아니라
  내용으로 가립니다.
- `Content-Type`은 직접 적지 마세요. 브라우저가 붙입니다.
- 폼 하나가 한 시간에 500MB까지 받습니다. 보낸 파일은 관리자만 볼 수 있고 공개 주소가 없습니다.

## 1:1 문의

방문자의 문의를 보내고, 로그인한 회원에게 자기 문의와 답변을 보여 줍니다. 플러그인은 `inquiries`입니다.

### 동의 문구 읽기

```http
GET /api/inquiries/public?locale=ko
```

```json
{
  "consent": {
    "label": "개인정보 수집·이용에 동의합니다.",
    "details": "수집 목적: 문의 확인과 답변\n수집 항목: 이름, 이메일, 문의 내용, 첨부 파일\n보유 기간: 처리를 마친 날부터 3년\n…"
  }
}
```

둘 다 화면에 보여 주고, 방문자가 직접 체크하게 하세요.

### 문의 보내기

```http
POST /api/inquiries/public/submit
Idempotency-Key: 0f9d1c5a-3b7e-4f52-8a6d-2c4b6e8f0a1c

{
  "name": "김하늘",
  "email": "sky@example.com",
  "title": "주차 문의",
  "body": "주차장이 있나요?",
  "agreed": true,
  "locale": "ko"
}
```

```json
{ "inquiryId": "257f8c4c7ea2b3b56c6962289dea6bd5" }
```

- `locale` 말고는 모두 꼭 필요합니다. 답변 메일은 `locale`의 언어로 나갑니다.
- 틀리면 `400 INVALID_FIELDS`이고 `problems`에 칸마다 까닭이 있습니다.
- 이름은 50자, 제목은 200자, 내용은 10,000자까지입니다.
- 사이트 전체에서 한 시간에 100건, 파일 500MB까지 받고, 넘으면 `429`입니다.

파일이 있으면 이렇게 보냅니다. 첫 조각은 `inquiry`에 위의 JSON, 그 뒤로 파일을 모두 `files`라는 이름으로 붙입니다. 3개까지, 하나에
10MB, 모두 20MB까지입니다.

```http
POST /api/inquiries/public/submit-files
```

### 회원이 보낼 때

[회원의 토큰](#로그인-상태)을 함께 보내면 그 회원의 문의가 됩니다. **로그인이 끝났으면 `401 SIGNED_OUT`이고 문의는 접수되지 않습니다.**
이때는 이렇게 하세요.

1. 쓰던 글을 지우지 않습니다.
2. **다시 로그인**과 **로그인하지 않고 보내기**를 함께 보여 줍니다. 이용이 제한된 회원은 로그인할 수 없어, 까닭을 물으려면 뒤의 것이
   필요합니다.
3. 로그인하지 않고 보낼 때는 토큰을 빼고 같은 내용을 보냅니다. 답변은 메일로만 간다고 알려 주세요.

### 내 문의

```http
GET /api/inquiries/public/mine?page=1
Authorization: Bearer <회원의 토큰>
```

```json
{
  "inquiries": [
    {
      "id": "7c07d7bc715ab9e70c03a68e23a28ab8",
      "title": "주차 문의",
      "body": "주차장이 있나요?",
      "state": "done",
      "files": ["현장 사진.jpg"],
      "answers": [{ "body": "<p>지하 1층에 있습니다.</p>", "sentAt": "2026-12-27T01:10:00+00:00" }],
      "createdAt": "2026-12-26T18:23:41.423241+00:00"
    }
  ],
  "total": 1,
  "page": 1,
  "pageSize": 20
}
```

- `state`는 `received`(접수), `working`(처리 중), `done`(완료)입니다.
- 답변은 관리자가 보낸 바로 뒤에 나옵니다. 메일이 도착하지 않아도 여기서는 볼 수 있습니다.
- 답변의 `body`는 HTML이고 이미지는 [본문과 같은 방법](#본문과-이미지)으로 바꿉니다. 문의의 `body`는 HTML이 아닌 글입니다.

## 회원

가입, 로그인, 내 정보, 비밀번호 재설정, 탈퇴를 사이트의 화면에서 합니다. 플러그인은 `members`이고, 관리자가 **회원 설정**에서 가입
방법을 켜야 됩니다. 업체 계정으로 하는 것은 [간편 가입](#간편-가입)에 있습니다.

### 로그인 상태

로그인하면 `token`을 줍니다. 회원의 정보를 다루는 주소에는 이것을 함께 보냅니다.

```text
Authorization: Bearer 2f8d8cf4e87854d2…
```

- 로그인은 마지막으로 쓴 뒤 **12시간**, 가입이나 로그인 때 `stays: true`를 보냈으면 **30일** 이어집니다.
- **`401 SIGNED_OUT`이 오면 토큰을 지우고 로그인 화면을 보여 주세요.** 로그인이 끝났거나, 이용이 제한됐거나, 탈퇴한 것입니다. 쓰던 글은
  지우지 않습니다.
- 토큰을 가진 사람은 그 회원으로 로그인한 것과 같습니다. 주소에 넣거나 로그에 남기지 마세요. 사이트의 서버가 `HttpOnly` 쿠키에 담아
  두고 대신 불러 주는 것이 가장 안전합니다.

### 가입할 때 물을 것

```http
GET /api/members/public
```

```json
{
  "passwordSignUp": true,
  "usernames": "chosen",
  "minPasswordLength": 10,
  "documents": [
    {
      "slug": "terms",
      "names": { "en": "Terms of service", "ko": "이용약관" },
      "required": true,
      "version": 1
    }
  ],
  "services": [{ "service": "kakao", "join": true }]
}
```

- **`passwordSignUp`:** `false`면 비밀번호로 가입할 수 없습니다.
- **`usernames`:** `chosen`이면 아이디를 정하게 하고, `email`이면 이메일로 로그인하니 아이디를 묻지 않습니다.
- **`documents`:** 동의를 물을 약관입니다. 글은 [약관 하나](#약관-하나)에서 `slug`로 읽습니다. `required`가 `false`면 거절해도 가입됩니다.
- **`services`:** 간편 가입 업체입니다. `join`이 `false`면 이미 가입한 회원의 로그인에만 씁니다.

### 가입

```http
POST /api/members/public/join

{
  "username": "sky1004",
  "name": "김하늘",
  "email": "sky@example.com",
  "phone": "010-1234-5678",
  "password": "blue-river-4821",
  "isFourteenOrOlder": true,
  "consents": [{ "slug": "terms", "version": 1, "agreed": true }],
  "stays": false,
  "locale": "ko"
}
```

```json
{
  "token": "98c98f23d8088716…",
  "expiresAt": "2026-12-27T06:23:40.414691+00:00",
  "restriction": null,
  "pending": null
}
```

가입하면 바로 로그인됩니다. 틀린 칸은 `400 INVALID_FIELDS`의 `problems`에 한꺼번에 옵니다.

| 칸 | 규칙 |
|---|---|
| `username` | 영문 소문자, 숫자, `_`, `-`로 4~32자. 대문자는 소문자로 바꿔 저장합니다. `usernames`가 `chosen`일 때만 보냅니다 |
| `name` | 50자까지 |
| `email` | 다른 회원이 쓰지 않는 것 |
| `phone` | 없어도 됩니다. 숫자만 남겨 저장합니다 |
| `password` | 10~128자. 쉬운 것(`obvious`)과 아이디·이메일과 같은 것(`sameAsAccount`)은 안 됩니다 |
| `isFourteenOrOlder` | **꼭 `true`여야 합니다.** 화면에서 만 14세 이상인지 물으세요. 법정대리인의 동의를 받는 기능이 아직 없어 **14세 미만은 가입할 수 없습니다** |
| `consents` | `documents`마다 하나씩. 거절한 것도 `agreed: false`로 보냅니다 |

- **`email`이 `taken`이면 이렇게 알려 주기를 권합니다.** "이 이메일로는 가입할 수 없습니다. 이미 가입했다면 로그인하고, 로그인되지 않으면
  고객센터에 문의하세요." 이용 제한 중에 탈퇴한 사람의 이메일도 똑같이 답하기 때문입니다.
- **`consents`가 `outdated`면** 그사이 새 약관이 시행된 것입니다. 가입 화면을 다시 읽어 새 약관을 보여 주고 다시 물으세요.
- 사이트 전체에서 한 시간에 1,000명까지 가입합니다.

### 로그인

```http
POST /api/members/public/sign-in

{ "username": "sky1004", "password": "blue-river-4821", "stays": true }
```

이메일로 로그인하는 사이트도 `username`에 이메일을 넣습니다.

```json
{
  "token": "2f8d8cf4e87854d2…",
  "expiresAt": "2027-01-25T18:23:40.654050+00:00",
  "restriction": null,
  "pending": { "documents": [], "age": false }
}
```

세 가지를 차례로 확인하세요.

1. **`restriction`이 있으면 로그인되지 않은 것입니다**(`token`이 `null`). `until`은 제한되는 마지막 날이고, 끝이 없으면 `null`입니다. `reason`은
   관리자가 쓴 사유입니다. 보여 줄지는 사이트에서 정합니다.
2. **`pending`에 할 일이 있으면** 다른 화면보다 먼저 보여 줍니다. 로그인은 이미 됐습니다. `documents`는 새로 동의할 약관이고, `age`가 `true`면
   만 14세 이상인지 물어야 합니다. 답은 [동의 보내기](#동의-보내기)로 보냅니다. 답하기 전에
   무엇을 막을지는 사이트가 정합니다. 열린 CMS는 막지 않습니다.
3. 아무것도 없으면 끝입니다.

아이디나 비밀번호가 틀리면 `401 WRONG_PASSWORD`입니다. **다섯 번 틀리면 5분 동안 잠기고** `429 LOCKED`가 옵니다. `lockMinutes`에 몇 분인지
있습니다.

### 로그아웃

```http
POST /api/members/public/sign-out
Authorization: Bearer <회원의 토큰>
```

```json
{ "done": true }
```

### 내 정보

```http
GET /api/members/public/me
Authorization: Bearer <회원의 토큰>
```

```json
{
  "id": "f070aa46e2fd38e4051b7d34e3589a90",
  "username": "sky1004",
  "name": "김하늘",
  "email": "sky@example.com",
  "phone": "01012345678",
  "kind": "general",
  "locale": "ko",
  "joinedAt": "2026-12-26T18:23:40.412628+00:00",
  "logins": ["kakao"],
  "hasPassword": true,
  "consents": [
    {
      "slug": "terms",
      "names": { "en": "Terms of service", "ko": "이용약관" },
      "required": true,
      "version": 1,
      "decision": "agreed",
      "decidedAt": "2026-12-26T18:23:40.414421+00:00"
    }
  ],
  "pending": { "documents": [], "age": false }
}
```

- **`kind`:** 회원 유형의 공개 API 이름입니다. 유형마다 다른 것을 보여 줄 때 씁니다.
- **`logins`:** 연결한 간편 가입 업체입니다.
- **`hasPassword`:** `false`면 간편 가입만 쓰는 회원입니다. 비밀번호를 만들 수 없으니 **비밀번호 바꾸기를 숨기세요.** 이메일을 바꾸거나 탈퇴할 때 비밀번호 대신
  [업체로 본인 확인](#업체로-본인-확인)을 합니다.
- **`decision`:** `agreed`(동의), `refused`(거절), `withdrawn`(동의했다가 거둠)입니다.

이름, 전화, 메일의 언어는 이렇게 바꿉니다. 바꿀 것만 보내고, `phone`은 빈 글자로 보내면 지웁니다. 답은 위와 같습니다.

```http
PATCH /api/members/public/me
Authorization: Bearer <회원의 토큰>

{ "phone": "010-9876-5432" }
```

### 동의 보내기

```http
POST /api/members/public/consents
Authorization: Bearer <회원의 토큰>

{ "consents": [{ "slug": "news", "version": 1, "agreed": false }] }
```

새 약관에 동의하거나, 선택 동의를 거둘 때 씁니다. 필수 약관의 동의는 거둘 수 없고, 거두려면 탈퇴해야 합니다. `pending.age`에 답할
때는 `"isFourteenOrOlder": true`를 보냅니다. 답은 [내 정보](#내-정보)와 같습니다.

### 이메일과 비밀번호 바꾸기

둘 다 지금 비밀번호를 한 번 더 받습니다.

```http
POST /api/members/public/email
Authorization: Bearer <회원의 토큰>

{ "email": "new@example.com", "password": "blue-river-4821" }
```

```http
POST /api/members/public/password
Authorization: Bearer <회원의 토큰>

{ "current": "blue-river-4821", "password": "green-river-4821" }
```

이메일의 답은 [내 정보](#내-정보)와 같습니다. **비밀번호를 바꾸면 모든 기기에서 로그아웃되고 새 `token`이 옵니다.** 답은
[가입](#가입)과 같으니, 가지고 있던 토큰을 이것으로 바꾸세요.

### 비밀번호 재설정

1. 회원이 이메일을 적으면 이렇게 부릅니다.

```http
POST /api/members/public/forgot

{ "email": "sky@example.com", "locale": "ko" }
```

```json
{ "done": true }
```

2. 답은 **가입했는지와 관계없이 늘 같습니다.** "가입한 이메일이면 메일을 보냈습니다"처럼 알려 주세요.
3. 메일의 링크는 관리자가 **회원 설정**에 적은 사이트 화면으로 `?token=…`을 붙여 옵니다. 그 화면에서 새 비밀번호를 받아 보냅니다.

```http
POST /api/members/public/reset

{ "token": "주소에 붙어 온 값", "password": "green-river-4821" }
```

```json
{ "done": true }
```

- 링크는 30분 동안 한 번만 됩니다. 지났거나 이미 쓴 것은 `400 RESET_OVER`이니 처음부터 다시 하게 하세요.
- 바꾸면 모든 기기에서 로그아웃됩니다. 로그인 화면으로 보내 주세요.
- 메일은 회원 한 명에게 한 시간에 세 번까지 갑니다. **넘어도 답은 같고 메일만 가지 않습니다.** 간편 가입만 쓰는 회원에게는 업체로 로그인하라는 메일이 갑니다.

### 탈퇴

```http
POST /api/members/public/leave
Authorization: Bearer <회원의 토큰>

{ "password": "blue-river-4821" }
```

```json
{ "stillConnected": ["kakao"] }
```

되돌릴 수 없으니 먼저 한 번 더 물으세요. **`stillConnected`가 비어 있지 않으면 그 자리에서 꼭 알려 주세요.** 업체와의 연결을 끊지 못한
것이고, 회원만 업체의 설정에서 끊을 수 있습니다. 탈퇴한 뒤에는 연락할 방법이 없습니다. 예: "탈퇴했습니다. 카카오 연결은 끊지 못했습니다.
카카오의 '연결된 서비스 관리'에서 직접 끊어 주세요."

## 간편 가입

카카오, 네이버, Google, Apple 계정으로 가입하고 로그인합니다. 업체의 키는 열린 CMS 안에만 있고 사이트에는 필요 없습니다. 업체에 앱을
등록하고 키를 넣는 것은 관리자가 **회원 설정**에서 합니다.

### 순서

1. **시작합니다.** `returnTo`는 회원 설정의 '로그인 뒤 돌아갈 주소'에 적힌 것과 똑같아야 합니다.

```http
POST /api/members/public/social/start

{ "service": "kakao", "returnTo": "https://www.example.com/login" }
```

```json
{ "url": "https://kauth.kakao.com/oauth/authorize?…", "secret": "b41c7e…" }
```

2. **`secret`을 `sessionStorage`에 담고, 브라우저를 `url`로 보냅니다.** 10분 안에 마쳐야 합니다.
3. **방문자가 `returnTo`로 돌아옵니다.** 주소에 `?ticket=…`이 붙어 있습니다. 그만뒀으면 `?error=cancelled`, 업체에서 실패했으면
   `?error=failed`입니다.
4. **마칩니다.**

```http
POST /api/members/public/social/finish

{ "ticket": "주소에 붙어 온 값", "secret": "b41c7e…", "stays": true }
```

```json
{
  "token": null,
  "expiresAt": null,
  "pending": null,
  "restriction": null,
  "joining": {
    "name": "김하늘",
    "email": "sky@example.com",
    "documents": [
      {
        "slug": "terms",
        "names": { "en": "Terms of service", "ko": "이용약관" },
        "required": true,
        "version": 1
      }
    ]
  },
  "barredUntil": null,
  "connected": null,
  "confirmation": null
}
```

5. **답에서 채워진 칸을 봅니다.**

| 채워진 칸 | 뜻과 할 일 |
|---|---|
| `token` | 로그인됐습니다. [로그인](#로그인)처럼 `pending`을 확인합니다 |
| `restriction` | 이용이 제한된 회원입니다. 로그인되지 않았습니다 |
| `joining` | 처음 온 사람입니다. 아래 6번으로 갑니다 |
| `barredUntil` | 이용 제한 중에 탈퇴한 사람입니다. 이날이 지나야 다시 가입할 수 있습니다 |

6. **처음 온 사람에게는 약관 동의와 나이를 묻습니다.** 같은 `ticket`과 `secret`에 답을 더해 30분 안에 `finish`를 다시 부릅니다. 이번에는
   `token`이 옵니다. 이름과 이메일은 업체가 주지 않았으면 `null`입니다.

```http
POST /api/members/public/social/finish

{
  "ticket": "같은 값",
  "secret": "b41c7e…",
  "isFourteenOrOlder": true,
  "consents": [{ "slug": "terms", "version": 1, "agreed": true }]
}
```

| `code` | 뜻과 할 일 |
|---|---|
| `ALREADY_MEMBER` | 같은 이메일의 회원이 있습니다. 저절로 합치지 않습니다. 전에 쓰던 방법으로 로그인한 뒤 연결하라고 알려 주세요 |
| `SERVICE_OFF`, `SIGN_UP_OFF` | 업체를 껐거나, 새로 가입할 수 없는 업체입니다 |
| `UNKNOWN_RETURN_URL` | `returnTo`가 회원 설정에 없습니다 |
| `VISIT_OVER` | 시간이 지났거나 이미 쓴 `ticket`입니다. 처음부터 다시 합니다 |

### 로그인한 회원이 업체를 연결하고 끊기

**연결**은 [순서](#순서)와 같고, 시작할 때 토큰과 함께 세 가지를 더 보냅니다. 마치면 `connected`에 업체의 이름이 옵니다. `finish`에도
토큰을 보냅니다.

```http
POST /api/members/public/social/start
Authorization: Bearer <회원의 토큰>

{
  "service": "kakao",
  "returnTo": "https://www.example.com/login",
  "purpose": "connect",
  "password": "blue-river-4821"
}
```

**끊기**는 이렇게 합니다. 마지막 남은 로그인 방법은 끊을 수 없습니다. `stillConnected`에 업체가 있으면 [탈퇴](#탈퇴)처럼 알려 주세요. 사이트의
로그인에는 어느 쪽이든 더 쓸 수 없습니다.

```http
POST /api/members/public/social/disconnect
Authorization: Bearer <회원의 토큰>

{ "service": "kakao" }
```

```json
{ "stillConnected": [] }
```

| `code` | 뜻과 할 일 |
|---|---|
| `ALREADY_CONNECTED` | 그 업체 계정은 연결할 수 없습니다. 다른 회원이 쓰고 있거나, 이 회원이 같은 업체의 다른 계정을 이미 연결했습니다 |
| `LAST_LOGIN` | 마지막 남은 로그인 방법이라 끊을 수 없습니다 |
| `NOT_CONNECTED` | 연결하지 않은 업체입니다 |

### 업체로 본인 확인

비밀번호가 없는 회원은 이미 연결한 업체로 본인을 확인합니다. 시작할 때 `"purpose": "confirm"`을 보내면 `finish`가 `confirmation`을 줍니다. 5분
안에 한 번, 이메일 바꾸기, 업체 연결, 탈퇴에서 `password` 대신 `confirmation`으로 보냅니다. 연결한 것과 다른 업체 계정으로 확인하면
`401 ANOTHER_ACCOUNT`이고, 시간이 지났거나 이미 쓴 `confirmation`은 `401 CONFIRMATION_OVER`입니다.

## 바뀐 것을 아는 방법

공개 API는 부를 때마다 지금 것을 줍니다. 사이트가 답을 담아 두고 쓴다면 두 가지를 함께 쓰세요.

- **웹훅:** 게시, 수정, 게시 내림, 삭제를 바로 알려 줍니다. 순서가 바뀌어 올 수 있으니, 무엇이 바뀌었는지만 보고 내용은 공개 API에서
  다시 읽습니다. 붙이는 방법은 [플러그인 안내](plugins.md#웹훅-webhooks)에, 보내는 모양과 서명은
  [Signed webhooks](../plugin-authoring.md#signed-webhooks)에 있습니다.
- **몇 분마다 다시 읽기:** 웹훅이 알리지 않는 것이 있습니다. 사이트 정보, 게시판의 이름·주소 이름·순서·분류,
  팝업의 보여 주는 방식, FAQ의 분류, 약관의 이름입니다. 게시판의 공개 여부를 바꾸면 그 안의 글마다 알립니다.

## 사이트를 열기 전에

- [ ] 번역이 없는 언어로 열었을 때 `lang`과 글의 언어가 맞습니다.
- [ ] 본문 안의 이미지가 나오고, 대체 텍스트가 있습니다.
- [ ] 새 창으로 열리는 링크를 화면낭독기가 알려 줍니다. 본문 안의 링크도 봅니다.
- [ ] 바뀐 주소(`410`)로 들어오면 새 주소로 갑니다. 없는 글은 사이트의 404 화면이 나옵니다.
- [ ] 폼과 문의에서 답이 끊겨도 쓰던 글이 남고, 다시 보내면 하나만 접수됩니다.
- [ ] `429`와 `503`일 때 방문자가 알아볼 말이 나옵니다.
- [ ] 로그인이 끝난 채 문의를 보내면 쓰던 글이 남습니다.
- [ ] 가입할 때 만 14세 이상인지 묻고, 필수와 선택 동의를 나눠 보여 줍니다.
- [ ] 탈퇴한 뒤 `stillConnected`가 오면 그 자리에서 알려 줍니다.
