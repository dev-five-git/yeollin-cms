# 시작하기

처음 받은 개발자가 관리자 화면을 켜고, 필요한 기능을 붙이고, 실행 파일을 만드는 데까지 갑니다. 고객사 서버에 설치하는 것은
[배포와 운영](deployment-and-security.md)에 있습니다.

- [열린 CMS는 무엇인가](#열린-cms는-무엇인가)
- [준비물](#준비물)
- [새 프로젝트 만들기](#새-프로젝트-만들기)
- [관리자 화면 켜기](#관리자-화면-켜기)
- [기능 붙이기](#기능-붙이기)
- [기능 빼기](#기능-빼기)
- [우리만의 기능 만들기](#우리만의-기능-만들기)
- [실행 파일 만들기](#실행-파일-만들기)
- [열린 CMS 업데이트하기](#열린-cms-업데이트하기)
- [폴더 구조](#폴더-구조)
- [자주 막히는 곳](#자주-막히는-곳)
- [열린 CMS 자체를 고칠 때](#열린-cms-자체를-고칠-때)

## 열린 CMS는 무엇인가

**관리자 화면을 조립하는 틀입니다.** 게시판, 회원, 폼 같은 기능이 하나씩 플러그인으로 나뉘어 있고, 프로젝트마다 필요한 것만 골라
실행 파일 하나로 만듭니다. 플러그인 하나에는 API(Rust), 화면(React), DB 구조가 함께 들어 있습니다.

- **관리자 화면만 있습니다.** 방문자가 보는 사이트는 따로 만들고, 열린 CMS의 [공개 API](api.md)로 내용을 가져옵니다.
- 화면을 먼저 보고 싶으면 [데모](https://dev-five-git.github.io/yeollin-cms/)를 엽니다. 설치할 것이 없고, 바꾼 내용은 그 탭에만
  남습니다.

## 준비물

| 도구 | 쓰는 곳 |
|---|---|
| [Rust](https://rustup.rs) (rustup) | 서버. 버전은 저장소에 적혀 있어 저절로 맞춰집니다. |
| [Bun](https://bun.sh) | 화면을 만들고 명령을 실행합니다. |
| Git | 열린 CMS를 GitHub에서 받아 옵니다. |

macOS와 리눅스에서 개발합니다. DB는 파일 하나(SQLite)라 따로 설치하지 않습니다.

## 새 프로젝트 만들기

**[service-template](https://github.com/dev-five-git/service-template)에서 시작합니다.** GitHub에서 [Use this template]으로 저장소를
만들어 받습니다. 열린 CMS 저장소를 복사하거나 포크하지 않습니다. 관리자 화면은 `apps/admin`에 있습니다.

```bash
git clone <만든 저장소의 주소> my-project
cd my-project
bun install
```

템플릿에는 방문자용 화면과 서비스 API도 들어 있습니다. 이 글에서는 관리자 화면만 켭니다.

## 관리자 화면 켜기

```bash
cd apps/admin
bun dev
```

처음에는 서버를 통째로 만들어 몇 분 걸릴 수 있습니다. 다음부터는 빠릅니다. 준비되면 로그에 **설치 확인 키**가 나옵니다.

```text
No administrator exists. Open /setup and enter this one-time key: 7H9K-YBT4-QZPK
```

1. <http://localhost:3001/setup>을 열어 키를 넣습니다.
2. 첫 관리자의 아이디, 이름, 이메일, 비밀번호를 정합니다. 비밀번호는 10자 이상이고, `1234567890`처럼 쉬운 것이나 아이디·이메일과 같은 것은 쓸 수 없습니다.
3. 사이트 이름과 기본 언어, 시간대를 정합니다.
4. 바로 로그인되고 2단계 인증을 권합니다. 개발할 때는 [나중에 하고 대시보드로]를 누르면 됩니다.

`apps/admin`에 생기는 `db.sqlite`가 DB이고 `storage`가 올린 파일입니다. 둘을 지우면 처음부터 다시 시작합니다. 둘 다 커밋되지
않습니다.

**켤 때마다 다시 로그인하지 않으려면** `JWT_SECRET`을 정합니다. 정하지 않으면 켤 때마다 새로 만들어집니다.
`.env.local`은 커밋되지 않지만 `.env`는 커밋되니, 비밀 값은 `.env.local`에만 적습니다.

```bash
echo "JWT_SECRET=$(openssl rand -base64 48)" >> apps/admin/.env.local   # 한 번만 합니다
```

## 기능 붙이기

템플릿에는 대시보드, 사이트 설정, 활동 기록, 관리자·보안, 휴지통, 백업·복원과 예제가 들어 있습니다. 나머지는 명령 하나로 붙입니다.
저장소의 맨 위에서 실행합니다.

```bash
bun yeollin plugin add boards
```

`apps/admin/Cargo.toml`과 `apps/admin/src/main.rs`의 목록에 저절로 들어갑니다. **메뉴는 이 목록의 순서대로 나옵니다.** 붙인 뒤에는
`bun dev`를 다시 켭니다. 플러그인마다 화면과 정할 것은 [플러그인 목록과 안내](plugins.md)에 있습니다.

| 이름 | 기능 | 함께 필요한 것 |
|---|---|---|
| `content` | 페이지 | |
| `boards` | 게시판. 공지사항, 보도자료, 자료실 | |
| `faq` | 자주 묻는 질문 | |
| `banners` | 배너 | `media` |
| `popups` | 팝업 | |
| `media` | 이미지와 문서 보관함 | |
| `search` | 모든 콘텐츠에서 찾기 | |
| `forms` | 폼과 응답함 | |
| `inquiries` | 1:1 문의와 메일 답변 | `mail` |
| `mail` | 메일 서버 연결, 메일 문구, 발송 이력 | |
| `policies` | 약관과 방침 | |
| `members` | 방문자의 가입과 로그인 | `mail`, `policies` |
| `redirects` | 옛 주소를 새 주소로 보내기 | |
| `webhooks` | 저장이나 게시를 다른 서비스에 알리기 | |
| `disposal` | 개인정보 보관 기간과 파기 | |
| `backup` | 매일 백업하고 되돌리기. **템플릿에 들어 있습니다** | |

- **함께 필요한 것이 빠지면** 만들 때 멈추고 ``members` needs `mail``처럼 알려 줍니다.
- **개인정보를 다루는 플러그인**(폼, 문의, 메일, 회원, 파기, 백업)에는 활동 기록(`audit-log`)이 꼭 있어야 합니다. 템플릿에는 들어 있으니
  빼지만 않으면 됩니다. 이런 플러그인을 넣으면 `disposal`도 함께 넣는 것을 권합니다.
- **백업은 빼지 않는 것을 권합니다.** 업데이트는 [지금 백업]으로 시작하고, 백업이 없으면 앞의 버전으로 되돌릴 수 없습니다. 2026년
  12월 27일보다 먼저 만든 프로젝트에는 들어 있지 않으니, 업데이트한 뒤 `bun yeollin plugin add backup`으로 붙입니다.
- **붙여도 열린 CMS의 버전은 그대로입니다.** 지금 쓰는 버전에 없는 플러그인이면 아무것도 바꾸지 않고 알려 줍니다. 그때는 먼저
  [업데이트](#열린-cms-업데이트하기)합니다.

## 기능 빼기

`apps/admin/src/main.rs`의 `plugins: [...]`와 `apps/admin/Cargo.toml`에서 그 이름을 지웁니다. 메뉴와 화면, API가 함께 사라집니다. DB에
저장된 내용은 남아 있어서, 다시 붙이면 그대로 나옵니다.

**회원, 폼, 문의처럼 개인정보를 다루는 플러그인은 빼기 전에 저장된 개인정보를 먼저 지웁니다.** 빼면 보관 기간이 지나도 저절로
파기되지 않습니다.

**고객사에 납품하기 전에는 예제를 뺍니다.** 방법은 [예제 플러그인을 뺍니다](deployment-and-security.md#예제-플러그인을-뺍니다)에
있습니다.

## 우리만의 기능 만들기

프로젝트에만 필요한 기능은 플러그인으로 만듭니다. `apps/admin`에 화면을 직접 넣지 않습니다.

```bash
bun yeollin init orders          # plugins/orders를 만듭니다
bun yeollin plugin add orders    # 관리자 화면에 붙입니다
```

`bun dev`를 다시 켜면 메뉴에 나타납니다. 화면(`ui/`, `app/`)은 저장하면 바로 바뀌고, Rust나 `route.meta.json`을 고쳤을 때는 다시
켭니다. 자세한 방법은 [플러그인 만들기](plugin-authoring.md)에 있습니다.

## 실행 파일 만들기

```bash
cd apps/admin
bun run build
```

저장소의 `target/release/admin`이 화면과 API가 모두 든 실행 파일입니다. 플러그인을 붙이거나 뺀 뒤에 `yeollin.lock`이 맞지 않는다고
멈추면, `bun yeollin build`를 한 번 실행하고 바뀐 `yeollin.lock`을 커밋합니다.

**고객사에 줄 파일은 이렇게 만들지 않습니다.** 오래된 리눅스에서도 켜지게
[정해진 방법](deployment-and-security.md#오래된-리눅스에서도-켜지게-만들기)으로 만듭니다.

## 열린 CMS 업데이트하기

버전은 업데이트할 때만 올라갑니다. 지금 쓰는 버전은 `Cargo.toml`에서 열린 CMS의 `tag`에 적혀 있습니다. `cargo update`만 하면
다른 Rust 라이브러리만 올라가고 열린 CMS는 그대로입니다.

1. [변경 기록](changelog.md)의 '올릴 때 할 일'을 읽습니다. 앱의 코드를 바꿔야 하면 자세한 것은 영어
   [Changelog](../../CHANGELOG.md)의 *Upgrading*에 있습니다.
2. 열린 CMS의 `tag`를 모두 새 버전으로 바꿉니다. 저장소 맨 위의 `Cargo.toml`과 `apps/admin/Cargo.toml`에 있습니다.
3. **두 곳을 모두 바꿨는지 확인합니다.** 하나라도 옛 버전으로 남으면 두 버전이 함께 들어가 빌드되지 않습니다. 이 명령에 나오는
   줄의 `tag`가 모두 새 버전이면 됩니다.

   ```bash
   grep -n yeollin-cms Cargo.toml apps/admin/Cargo.toml
   ```

4. 올리고, 화면의 라이브러리도 다시 적습니다.

   ```bash
   cargo update -p yeollin-app
   rm apps/admin/yeollin.lock && bun yeollin build --skip-backend
   ```

5. 켜서 화면을 확인하고 `Cargo.toml`, `Cargo.lock`, `yeollin.lock`을 커밋합니다.

새 버전으로 켠 DB는 앞의 버전으로 켜지지 않습니다. 고객사 서버를 올리는 순서는 [업데이트](deployment-and-security.md#업데이트)에
있습니다.

## 폴더 구조

```text
apps/admin/
├── Cargo.toml          # 넣을 플러그인
├── src/main.rs         # 플러그인의 순서와 서버 설정
├── yeollin.lock        # 화면 라이브러리의 버전. 커밋합니다
├── .yeollin/           # 조립한 화면. 만들 때마다 새로 쓰니 고치지 않습니다
├── db.sqlite           # 개발용 DB
└── storage/            # 개발용으로 올린 파일
plugins/<이름>/
├── src/lib.rs          # 플러그인의 이름과 설명, 필요한 것
├── src/routes/         # API. /api/<이름> 아래에 열립니다
├── app/                # 화면의 주소. page.tsx와 메뉴 설정(route.meta.json)
└── ui/                 # 화면의 내용: 컴포넌트, 문구, API 부르기
Cargo.lock              # 열린 CMS와 Rust 라이브러리의 버전. 커밋합니다
```

## 자주 막히는 곳

| 이럴 때 | 까닭과 방법 |
|---|---|
| `/setup`에 넣을 키를 모름 | `bun dev`의 로그에 나옵니다. 다시 켜면 새 키가 나오고, 마지막 것을 씁니다. |
| 켤 때마다 로그아웃됨 | `JWT_SECRET`을 정하지 않았습니다. |
| `JWT_SECRET`이 짧다며 켜지지 않음 | 32바이트 이상이어야 합니다. |
| 관리자 비밀번호를 잊음 | 개발용이면 `db.sqlite`를 지우고 다시 시작합니다. |
| `a newer version of the application has changed the database` | 새 버전이나 다른 가지에서 쓰던 DB입니다. 그 버전으로 돌아가거나, 개발용이면 `db.sqlite`를 지웁니다. |
| 플러그인을 붙였는데 메뉴에 없음 | `bun dev`를 다시 켭니다. `bun yeollin plugin doctor`가 빠진 곳을 알려 줍니다. |
| 3001번 포트를 이미 씀 | 다른 터미널에서 켜 둔 서버를 끕니다. |

## 열린 CMS 자체를 고칠 때

플러그인이나 공통 화면에 버그가 있거나 빠진 기능이 있으면, 프로젝트에 복사하지 않고 [열린 CMS](https://github.com/dev-five-git/yeollin-cms)에서
고칩니다. 그 저장소에서는 예제 앱을 켭니다.

```bash
bun install
cd apps/example-app
cargo run -p yeollin-cli -- dev
```

모든 플러그인이 들어 있고 주소는 똑같이 <http://localhost:3001>입니다. 검사하는 방법과 PR 규칙은
[Getting started](../getting-started.md)와 [CONTRIBUTING](../../CONTRIBUTING.md)(영어)에 있습니다.
