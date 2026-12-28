# 배포와 운영

열린 CMS로 만든 관리자 화면을 고객사 서버에 설치하고, 업데이트하고, 문제가 생겼을 때 되돌리는 방법입니다.
설치하는 순서대로 적었습니다. 로그인과 권한이 안에서 어떻게 동작하는지는 영어 문서
[Deployment and security](../deployment-and-security.md)에 더 자세히 있습니다.

- [무엇을 설치하나](#무엇을-설치하나)
- [서버 준비](#서버-준비)
- [실행 파일 만들기](#실행-파일-만들기)
- [설치하기](#설치하기)
- [환경변수](#환경변수)
- [첫 관리자 만들기](#첫-관리자-만들기)
- [HTTPS와 프록시](#https와-프록시)
- [인터넷이 없는 서버](#인터넷이-없는-서버)
- [백업](#백업)
- [업데이트](#업데이트)
- [앞의 버전으로 되돌리기](#앞의-버전으로-되돌리기)
- [문제가 생겼을 때](#문제가-생겼을-때)
- [`JWT_SECRET`이 바뀌면](#jwt_secret이-바뀌면)
- [알려진 한계](#알려진-한계)
- [점검표](#점검표)

## 무엇을 설치하나

**실행 파일 하나입니다.** 화면, API, 글꼴이 모두 그 안에 있습니다. Node, 웹 서버용 파일, 별도의 DB 서버는
필요하지 않습니다. 서버가 돌면서 만드는 것은 두 가지입니다.

| 만드는 것 | 있는 곳 | 내용 |
|---|---|---|
| `db.sqlite` | 서버를 실행한 폴더 | 콘텐츠, 회원, 설정, 활동 기록 |
| 저장 폴더 | `YEOLLIN_STORAGE_DIR` | 올린 파일, 지운 개인정보의 목록, 백업(다른 폴더를 정하지 않았을 때) |

**둘은 늘 함께 다룹니다.** 한쪽만 옮기거나 되돌리면 파일이 없는 미디어나 주인 없는 파일이 생깁니다.

## 서버 준비

- **리눅스만 지원합니다.** 직접 설치해도 되고 컨테이너에서 돌려도 됩니다. macOS는 개발할 때만 쓰고,
  Windows는 지원하지 않습니다.
- **서버는 한 대, 프로세스도 하나만 켭니다.** DB가 파일 하나이고, 로그인 잠금 횟수도 프로세스 안에서 셉니다.
- 백업을 둘 **다른 디스크**를 하나 준비합니다. 같은 디스크에 두면 디스크가 고장 날 때 백업도 함께 잃습니다.
- 바깥에는 HTTPS를 맡는 프록시(nginx 등)만 열고, 이 서버의 포트는 직접 열지 않습니다.

## 실행 파일 만들기

인터넷이 되는 컴퓨터에서 만듭니다. Rust와 Bun이 필요하고, 고객사 서버에는 둘 다 설치하지 않습니다.

### 예제 플러그인을 뺍니다

[service-template](https://github.com/dev-five-git/service-template)의 관리자 앱에는 예제 플러그인 `example`이 들어 있습니다. 그대로
만들면 고객사의 메뉴에 예제가 나옵니다. 이렇게 뺍니다.

- `apps/admin/src/main.rs`의 `plugins: [...]`에서 `example`
- `apps/admin/Cargo.toml`의 `example = { ... }` 줄
- `plugins/example` 폴더
- **직접 만든 플러그인이 하나도 없으면** 맨 위 `Cargo.toml`의 `members`에서 `"plugins/*"`도 지웁니다. 남겨 두면 빈 폴더를 읽다가
  `failed to read plugins/*/Cargo.toml`로 멈춥니다. 나중에 플러그인을 만들면 다시 넣습니다.
- `scripts/check-image.sh`의 끝부분은 `/api/example`을 불러 봅니다. 우리 플러그인의 주소로 바꾸거나 그 부분을 지웁니다.

### 오래된 리눅스에서도 켜지게 만들기

**실행 파일은 만든 곳보다 오래된 리눅스에서 켜지지 않습니다.** 정확히는 glibc의 버전(`ldd --version`)입니다. 예를 들어 최신
Debian에서 만든 것은 Ubuntu 22.04나 Rocky Linux 8, 9에서 켜지지 않습니다.

**그래서 납품하는 파일은 늘 Ubuntu 18.04 컨테이너에서 만듭니다.** 고객사 서버의 버전을 잘못 알고 있어도 켜집니다. 화면은 이
컴퓨터에서 만들고, 마지막 단계만 컨테이너에서 합니다. 아래는 Apple Silicon 맥에서 x86-64 서버용으로 만드는 예입니다. 이렇게 만든
파일은 AlmaLinux 8과 Ubuntu 22.04, 24.04에서 켜 봤습니다.

```dockerfile
# build.Dockerfile
FROM ubuntu:18.04
RUN apt-get update -q && apt-get install -yq --no-install-recommends curl ca-certificates git build-essential cmake \
    pkg-config gcc-x86-64-linux-gnu g++-x86-64-linux-gnu libc6-dev-amd64-cross
RUN curl -fsSL https://sh.rustup.rs | sh -s -- -y --profile minimal --target x86_64-unknown-linux-gnu
ENV PATH=/root/.cargo/bin:$PATH \
    CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER=x86_64-linux-gnu-gcc \
    CC_x86_64_unknown_linux_gnu=x86_64-linux-gnu-gcc \
    CXX_x86_64_unknown_linux_gnu=x86_64-linux-gnu-g++ \
    AR_x86_64_unknown_linux_gnu=x86_64-linux-gnu-ar
```

```bash
(cd apps/admin && yeollin build --locked --skip-backend)   # 화면까지
docker build -t yeollin-builder -f build.Dockerfile .
docker run --rm -v "$PWD":/src -v yeollin-target:/t -e CARGO_TARGET_DIR=/t -w /src yeollin-builder sh -c '
  cargo build --release --locked --target x86_64-unknown-linux-gnu -p admin &&
  x86_64-linux-gnu-strip -o yeollin /t/x86_64-unknown-linux-gnu/release/admin'
```

`admin`은 앱의 패키지 이름입니다. 저장소의 맨 위 폴더에 `yeollin` 파일이 생깁니다. `--locked`는 `yeollin.lock`과 `Cargo.lock`에
적힌 버전 그대로 만들기 때문에 언제 만들어도 같은 것이 나옵니다.

이 컴퓨터에서 켜 보기만 할 때는 `apps/admin`에서 `yeollin build --locked`를 씁니다. `target/release/` 아래에 나옵니다.

### API 문서 화면은 끕니다

`yeollin_app!`에 `docs_url`과 `redoc_url`을 적으면 자동으로 만든 API 문서가 열립니다. **납품하는 앱에는 적지
않습니다.** 관리자용 API까지 모두 보이고, 화면을 외부 CDN에서 불러와 인터넷이 없으면 빈 화면이 나옵니다.
[service-template](https://github.com/dev-five-git/service-template)으로 시작한 앱에는 처음부터 없습니다.

## 설치하기

이 글에서는 실행 파일을 `/opt/yeollin/yeollin`, 데이터를 `/var/lib/yeollin`, 백업을 `/mnt/backup/yeollin`에
둡니다. 이름과 자리는 바꿔도 됩니다.

**1. 실행 파일을 옮기고 확인합니다.** 만든 컴퓨터와 서버에서 `sha256sum`의 값이 같아야 합니다.

```bash
sha256sum yeollin                       # 만든 컴퓨터와 서버에서 각각
sudo install -D -m 755 yeollin /opt/yeollin/yeollin
```

**2. 서버만 쓰는 계정과 폴더를 만듭니다.** 모든 회원의 정보가 들어가니 다른 계정은 읽지 못하게 합니다.

```bash
sudo useradd --system --home-dir /var/lib/yeollin --shell /usr/sbin/nologin yeollin
sudo install -d -m 700 -o yeollin -g yeollin /var/lib/yeollin /mnt/backup/yeollin
```

**3. 환경변수를 적습니다.** 비밀 값이 있으니 `root`만 읽게 합니다.

```bash
sudo sh -c 'umask 077; cat > /etc/yeollin.env' <<EOF
JWT_SECRET=$(openssl rand -base64 48 | tr -d '\n')
PORT=3001
YEOLLIN_STORAGE_DIR=/var/lib/yeollin/storage
YEOLLIN_BACKUP_DIR=/mnt/backup/yeollin
YEOLLIN_TRUSTED_PROXIES=127.0.0.1
EOF
```

**`JWT_SECRET`은 다른 안전한 곳에도 보관합니다.** 백업에는 들어 있지 않아서, 잃어버리면
[다시 넣어야 하는 것](#jwt_secret이-바뀌면)이 생깁니다. 백업과 같은 곳에는 두지 않습니다.

**4. systemd에 등록합니다.** `/etc/systemd/system/yeollin.service`:

```ini
[Unit]
Description=Yeollin CMS
After=network-online.target
Wants=network-online.target

[Service]
User=yeollin
Group=yeollin
WorkingDirectory=/var/lib/yeollin
EnvironmentFile=/etc/yeollin.env
ExecStart=/opt/yeollin/yeollin
Restart=always
RestartSec=2
UMask=0077
NoNewPrivileges=true
PrivateTmp=true
ProtectSystem=strict
ProtectHome=true
ReadWritePaths=/var/lib/yeollin -/mnt/backup/yeollin

[Install]
WantedBy=multi-user.target
```

- **`WorkingDirectory`를 꼭 적습니다.** DB는 실행한 폴더에 생기므로, 폴더가 달라지면 빈 DB로 새로 시작합니다.
- 백업 폴더 앞의 `-`는 백업 디스크가 빠져 있어도 사이트는 켜지게 합니다. 디스크를 다시 연결하면 서버도 다시 켭니다.
- **백업 폴더를 바꾸면 `ReadWritePaths`도 바꾸고 서버를 다시 켭니다.** 빠뜨리면 폴더의 권한이 맞아도 읽기 전용이라 백업하지 못합니다.

```bash
sudo systemctl daemon-reload
sudo systemctl enable --now yeollin
curl -fsS http://127.0.0.1:3001/health && echo 켜졌습니다
```

## 환경변수

| 이름 | 꼭 필요한가 | 내용 |
|---|---|---|
| `JWT_SECRET` | 예 | 로그인과 비밀 값을 지키는 열쇠. 32바이트보다 짧으면 서버가 켜지지 않습니다. |
| `YEOLLIN_STORAGE_DIR` | 예 | 올린 파일을 두는 폴더. 절대 경로로 적습니다. 비우면 실행한 폴더의 `storage`입니다. |
| `YEOLLIN_BACKUP_DIR` | 다른 디스크가 있으면 | 백업을 두는 폴더. 다른 디스크로, 서버마다 따로 정합니다. 비우면 저장 폴더의 `backups`입니다. |
| `YEOLLIN_TRUSTED_PROXIES` | 프록시가 있으면 | 앞에 있는 프록시의 주소. 쉼표로 여러 개, `10.0.0.0/8`처럼 범위로도 적습니다. |
| `PORT` | 아니요 | 여는 포트. 비우면 3001입니다. |
| `YEOLLIN_SETUP_KEY` | 아니요 | 첫 관리자를 만들 때 넣는 설치 확인 키. 글자와 숫자 12자 이상입니다. 비우면 서버가 만들어 로그에 적습니다. |
| `YEOLLIN_ADMIN_USERNAME`, `YEOLLIN_ADMIN_PASSWORD` | 아니요 | 첫 관리자를 화면 없이 만듭니다. 비밀번호는 10자 이상이고, 쉬운 것과 아이디와 같은 것은 쓸 수 없습니다. |
| `DATABASE_URL` | 아니요 | service-template으로 시작한 앱에서 DB 파일의 자리. 비우면 실행한 폴더의 `db.sqlite`입니다. |
| `RUST_LOG` | 아니요 | 로그를 얼마나 남길지. 비우면 앱에 정한 대로입니다. |

`YEOLLIN_DEV_PROXY`와 `YEOLLIN_EXPORT`는 개발과 빌드에만 씁니다. **서버에는 넣지 않습니다.**

`PORT`, `JWT_SECRET`, `YEOLLIN_STORAGE_DIR`, `DATABASE_URL`은 앱의 `main.rs`가 읽습니다. 앱에서 이름을 바꿨으면 그 이름을 씁니다.

## 첫 관리자 만들기

관리자가 한 명도 없으면 `/setup` 화면이 열립니다. 서버에 들어올 수 있는 사람만 아는 **설치 확인 키**를 넣어야 합니다.

```bash
sudo journalctl -u yeollin | grep 'one-time key'
```

- 키는 서버를 다시 켤 때마다 바뀝니다. 마지막에 나온 것을 씁니다.
- 5번 틀리면 그 주소는 5분 동안 잠깁니다.
- 관리자를 만들면 `/setup`은 닫힙니다.

화면 없이 만들려면 `YEOLLIN_ADMIN_USERNAME`과 `YEOLLIN_ADMIN_PASSWORD`를 적고 켭니다. **만든 뒤에는 두 줄을 지우고
다시 켭니다.** 이미 관리자가 있으면 아무 일도 하지 않아서, 비밀번호를 되돌리는 데는 쓸 수 없습니다.

들어간 뒤에 할 일입니다.

1. **관리자 계정**에서 관리자를 한 명 더 만듭니다. 한 명뿐이면 휴대폰을 잃어버렸을 때 도와줄 사람이 없습니다.
2. **접속 보안**에서 들어올 수 있는 주소와 2단계 인증이 필수인지 정합니다.
3. **기본 정보**에서 시간대를 확인합니다. 파기와 백업이 이 시간대로 돕니다.
4. 메일을 쓰면 **발송**에서 메일 서버를 연결하고 시험 메일을 보냅니다.

## HTTPS와 프록시

서버는 HTTP로만 말하고, 로그인 토큰은 쿠키로 오갑니다. **앞에 HTTPS를 맡는 프록시를 꼭 둡니다.** HTTPS로 열면 쿠키도 HTTPS로만
오갑니다. nginx의 예입니다.

```nginx
server {
    listen 443 ssl;
    server_name cms.example.com;
    ssl_certificate     /etc/nginx/tls/fullchain.pem;
    ssl_certificate_key /etc/nginx/tls/key.pem;

    # 문서는 50MB까지 올릴 수 있습니다. 비우면 nginx가 1MB에서 막습니다.
    client_max_body_size 51m;

    location / {
        proxy_pass http://127.0.0.1:3001;
        proxy_set_header Host $host;
        proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for;
        proxy_read_timeout 120s;
    }
}
```

**`YEOLLIN_TRUSTED_PROXIES`에 프록시의 주소를 적습니다.** 적지 않으면 모든 사람이 프록시의 주소로 보여서, 한 사람이
비밀번호를 5번 틀리면 다른 곳에서도 그 계정으로 로그인할 수 없고 활동 기록의 IP도 모두 같아집니다.

- 서버에서 보이는 프록시의 주소를 적습니다. 컨테이너에서는 보통 `127.0.0.1`이 아닙니다.
- nginx 앞에 로드 밸런서가 더 있으면 둘 다 적습니다.
- 우리 프록시만 적습니다. 여기에 적힌 주소가 보내는 `X-Forwarded-For`는 그대로 믿습니다.
- 맞는지는 **접속 보안** 화면에 나오는 내 주소로 확인합니다.

**프록시에서 보안 헤더를 덮어쓰지 않습니다.** 서버가 `X-Frame-Options`와 `Content-Security-Policy`를 보내, 다른 사이트가 관리자
화면을 틀 안에 띄우지 못하게 합니다. 프록시에서도 같은 이름의 헤더를 정하고 있으면 서버가 보낸 것이 그대로 남는지 확인합니다.

`/api/media/file`의 응답을 프록시나 CDN이 따로 저장하지 않게 합니다. 지운 파일이 계속 열릴 수 있습니다.

## 인터넷이 없는 서버

공공기관의 내부망처럼 바깥과 끊긴 서버에서도 됩니다. 관리자 화면은 글꼴까지 모두 서버에서 받고, 바깥으로 아무것도
요청하지 않습니다.

**설치와 업데이트는 파일로 합니다.** 실행 파일을 만들 때는 Rust와 화면 패키지를 받아야 해서 인터넷이 필요합니다.

1. 인터넷이 되는 컴퓨터에서 [실행 파일을 만듭니다](#실행-파일-만들기).
2. `sha256sum yeollin > yeollin.sha256`으로 확인값을 만듭니다.
3. 두 파일을 고객사가 정한 방법(보안 USB, 망연계 등)으로 옮깁니다.
4. 서버에서 `sha256sum -c yeollin.sha256`이 `OK`인지 보고 [설치](#설치하기)하거나 [업데이트](#업데이트)합니다.

서버에 따로 설치할 패키지는 없습니다.

**바깥 연결이 필요한 기능은 세 가지입니다.** 쓰지 않으면 다른 것은 그대로 됩니다.

| 기능 | 바깥과 끊겼을 때 | 방법 |
|---|---|---|
| 간편 가입 | 쓸 수 없음 | **회원 설정**에서 끕니다. 쓰려면 네이버, 카카오, Google, Apple 가운데 켠 업체의 주소를 방화벽에서 엽니다. |
| 메일 | 외부 메일 서버로는 못 보냄 | 내부망의 메일 서버를 연결합니다. 비밀번호 재설정, 문의 답변, 알림이 메일로 나갑니다. |
| 웹훅 | 슬랙 같은 외부 메신저로는 못 보냄 | 내부망의 주소로 보냅니다. 웹훅마다 **서버와 같은 내부망 주소로 보내기 허용**을 켜야 합니다. |

서버의 시각이 맞아야 합니다. 2단계 인증의 번호가 시각으로 만들어지기 때문입니다. 인터넷 시간 서버를 쓸 수 없으면 내부망의
시간 서버에 맞춥니다.

## 백업

`backup` 플러그인이 매일 새벽 4시에 DB와 올린 파일을 함께 백업합니다. **시스템 > 백업·복원**에서 직접 백업하고, 내려받고,
복원할 수 있습니다.

- 자동 백업은 14개를 남깁니다. 7개나 30개로 바꿀 수 있습니다. **어떤 백업도 30일을 넘기지 않습니다.** 파기한 개인정보가 남아
  있기 때문입니다. 자동 백업이 계속 실패할 때만 온전한 마지막 하나를 남깁니다.
- **백업 폴더는 서버마다 따로 씁니다.** 서버마다 오래된 백업을 지우기 때문입니다. 다른 서버가 쓰던 폴더면 백업하지 않고 화면에
  알립니다.
- **백업 폴더를 바꾸면 옛 백업을 새 폴더로 옮기거나 지웁니다.** 옛 폴더에 남은 것은 목록에 나오지 않고 저절로 지워지지도 않습니다.
- 백업 디스크가 빠져 있으면 빈 폴더에 쓰지 않고 실패로 알립니다.
- **쓰던 백업 폴더가 읽기 전용으로 바뀌면 디스크가 고장 나는 중일 수 있습니다.** 남은 백업부터 내려받습니다. 그다음 새 디스크로
  백업 폴더를 옮기고, `YEOLLIN_BACKUP_DIR`과 `ReadWritePaths`를 바꾼 뒤 서버를 다시 켭니다.
- 서버 디스크에는 늘 1GB를 남깁니다. 모자라면 백업과 복원을 시작하지 않습니다.
- **내려받은 백업은 필요 없어지면 바로 지웁니다.** 모든 회원의 정보가 들어 있고, 서버 밖에서는 30일이 지나도 저절로 지워지지
  않습니다. 보관하는 동안에는 암호화된 곳에 둡니다.
- **고객사가 쓰기 전에 한 번 복원해 봅니다.** 되돌려 본 적이 없는 백업은 믿을 수 없습니다.

서버를 옮기거나 서버가 고장 났을 때의 순서는 [Backups](../backup.md#on-the-server)에 있습니다.

### 서버에서 명령으로

화면이 열리지 않을 때도 됩니다. **서버와 같은 계정, 같은 폴더, 같은 환경변수로** 실행합니다. 앞의 systemd 설정이면 이렇게 합니다.

```bash
sudo systemd-run --quiet --pipe --wait --uid=yeollin --gid=yeollin \
  --working-directory=/var/lib/yeollin --property=EnvironmentFile=/etc/yeollin.env \
  --setenv=RUST_LOG=error /opt/yeollin/yeollin backup list
```

| 명령 | 하는 일 |
|---|---|
| `backup list` | 백업의 목록과 ID |
| `backup restore <ID나 파일>` | 그 백업으로 되돌리면 어떻게 되는지 알려 줍니다. `--yes`를 붙이면 준비하고, **하루 안에** 서버를 다시 켜면 되돌아갑니다. |
| `backup use-folder` | 다른 서버가 쓰던 백업 폴더를 넘겨받습니다. 먼저 복원하고, 확인한 뒤에 합니다. |
| `auth recover-admin [아이디]` | 로그인할 수 있는 관리자가 없을 때 임시 비밀번호를 만듭니다. |
| `auth allow-every-address` | 접속을 허용한 주소에서 들어올 수 없을 때 그 제한을 끕니다. |

## 업데이트

실행 파일만 바꾸면 됩니다. DB는 새 버전이 처음 켜질 때 스스로 맞춥니다. **앞의 버전으로는 저절로 돌아가지 않으니, 올리기
직전에 꼭 백업합니다.**

**사용이 적은 시간에 하고, 관리자에게 미리 알립니다.** 바꾸는 동안 관리자 화면과 공개 API가 멈춥니다.

1. [변경 기록](changelog.md)에서 지금 버전 뒤의 '올릴 때 할 일'을 읽습니다. 환경변수나 앱의 코드를 바꿔야 할 수 있습니다.
2. 새 실행 파일을 서버로 옮기고 `sha256sum`을 견줍니다.

   ```bash
   sudo install -m 755 yeollin /opt/yeollin/next
   ```

3. **시스템 > 백업·복원**에서 [지금 백업]을 누릅니다.
4. **백업이 끝나면 곧바로 멈추고 바꿉니다.** 백업한 뒤 멈출 때까지 들어온 글, 가입, 응답은 되돌리면 사라집니다.

   ```bash
   sudo systemctl stop yeollin
   sudo cp -p /opt/yeollin/yeollin /opt/yeollin/before
   sudo mv /opt/yeollin/next /opt/yeollin/yeollin
   sudo systemctl start yeollin
   for i in $(seq 60); do curl -fsS http://127.0.0.1:3001/health && break; sleep 1; done
   ```

5. [되돌릴 때](#앞의-버전으로-되돌리기) 쓸 백업의 ID를 적어 둡니다. `backup list`에서 방금 만든 `manual`입니다.
6. 로그인해서 자주 쓰는 화면을 열어 보고, 로그에 `ERROR`가 없는지 봅니다.

`/opt/yeollin/before`는 새 버전으로 며칠 써 본 뒤에 지웁니다.

## 앞의 버전으로 되돌리기

**실행 파일과 데이터를 함께 되돌립니다.** 새 버전이 DB를 바꿨으면 실행 파일만 되돌려서는 켜지지 않습니다. 앞의 버전이 모르는
DB에 쓰면 나중에 문제가 생기기 때문입니다. 이때 DB는 그대로 두니, 새 실행 파일을 다시 넣고 켜면 잃는 것 없이 돌아갑니다.

**업데이트한 뒤에 들어온 것은 사이트에서 사라집니다.** 새로 쓴 글, 가입한 회원, 폼 응답, 1:1 문의가 모두 해당합니다. 활동 기록과
파기 내역, 회원이 거둔 동의만 되도록 옮겨 옵니다. 그래서 **사이트가 멈추거나 데이터가 잘못될 때만 되돌립니다.** 화면이 조금
불편한 정도면 고친 버전을 기다립니다.

**새 버전의 화면이 열리면, 되돌리기 전에 회원, 폼 응답, 1:1 문의를 엑셀로 내려받아 둡니다.** 업데이트한 뒤의 데이터는 '복원 직전'
백업으로 30일 동안 남지만, 새 버전의 것이라 앞의 버전으로는 복원할 수 없습니다. 새 버전으로 다시 올린 뒤에만 쓸 수 있습니다.

```bash
sudo systemctl stop yeollin
sudo mv /opt/yeollin/yeollin /opt/yeollin/failed
sudo cp -p /opt/yeollin/before /opt/yeollin/yeollin

# 앞의 버전으로, 올리기 직전의 백업을 준비합니다.
sudo systemd-run --quiet --pipe --wait --uid=yeollin --gid=yeollin \
  --working-directory=/var/lib/yeollin --property=EnvironmentFile=/etc/yeollin.env \
  --setenv=RUST_LOG=error /opt/yeollin/yeollin backup restore <백업 ID> --yes

sudo systemctl start yeollin
```

`Everything is ready`가 나온 뒤에 켭니다. 켜지면서 그 백업으로 돌아가고, 모든 사람이 다시 로그인합니다.

- **업데이트하기 직전에 만든 백업을 고릅니다.** `backup list`에 나오는 시각(UTC)으로 확인합니다. 새 버전이 DB를 바꾼 뒤에 만든
  백업은 앞의 버전이 받지 않습니다.
- 백업한 뒤에 지운 관리자 계정과 바꾼 비밀번호도 예전으로 돌아갑니다. 관리자 계정을 확인합니다.
- 까닭을 찾아 고친 뒤 다시 올릴 때는 [업데이트](#업데이트)를 처음부터 합니다.

## 문제가 생겼을 때

로그부터 봅니다. 서버가 켜지지 않는 까닭은 마지막 줄에 있습니다.

```bash
sudo journalctl -u yeollin -n 50 --no-pager
```

| 이럴 때 | 까닭과 방법 |
|---|---|
| 켜지지 않음 | `JWT_SECRET`이 32바이트보다 짧거나, `YEOLLIN_TRUSTED_PROXIES`에 주소가 아닌 것이 있거나, 폴더에 쓸 수 없습니다. |
| `a newer version of the application has changed the database` | 실행 파일이 DB보다 오래됐습니다. 새 실행 파일을 다시 넣거나(잃는 것 없음), [데이터까지 함께 되돌립니다](#앞의-버전으로-되돌리기). |
| `GLIBC_2.xx not found` | 서버의 리눅스가 만든 곳보다 오래됐습니다. [더 오래된 곳에서 만듭니다](#오래된-리눅스에서도-켜지게-만들기). |
| 처음 상태로 돌아간 것처럼 보임 | 실행한 폴더가 달라져 빈 DB로 시작했습니다. `WorkingDirectory`를 확인합니다. 원래 DB는 원래 폴더에 그대로 있습니다. |
| 큰 파일이 올라가지 않음 | 프록시가 막습니다. nginx는 `client_max_body_size`입니다. |
| 모든 사람의 IP가 같음 | `YEOLLIN_TRUSTED_PROXIES`에 프록시의 주소가 없습니다. |
| 관리자가 아무도 로그인하지 못함 | `auth recover-admin`을 실행합니다. 임시 비밀번호는 7일 동안 쓸 수 있고, 2단계 인증도 풀립니다. |
| 허용한 주소에서 들어올 수 없음 | `auth allow-every-address`를 실행합니다. 다시 켜지 않아도 됩니다. |
| 메일이나 웹훅이 멈춤 | 발송 이력과 웹훅 전송 이력에 까닭이 있습니다. `JWT_SECRET`이 바뀌었으면 비밀 값을 다시 넣습니다. |

## `JWT_SECRET`이 바뀌면

일부러 바꿨을 때도, 다른 `JWT_SECRET`을 쓰는 서버에 백업을 복원했을 때도 같습니다. 예전 값을 다시 넣으면 모두 원래대로 됩니다.

- 이미 로그인한 사람은 그대로 쓸 수 있습니다. **모두 로그아웃시키는 방법이 아닙니다.** 백업을 복원하면 모두 로그아웃됩니다.
- 2단계 인증을 쓰는 관리자는 앱의 번호 대신 **복구 코드**로 로그인하고 앱을 다시 연결합니다. 바꾸기 전에 복구 코드를 준비하라고
  알립니다.
- 메일 서버의 비밀번호, 웹훅의 서명 값, 간편 가입의 비밀 키를 다시 넣습니다. 그 전에는 메일과 웹훅, 간편 가입이 멈춥니다.

## 알려진 한계

- **아직 1.0 전입니다.** 버전마다 바뀌는 것이 있으니, 올리기 전에 변경 기록의 '올릴 때 할 일'을 읽습니다.
- **외부 보안 감사를 받지 않았습니다.** 개인정보를 저장하기 전에 [점검표](#점검표)를 먼저 확인합니다.
- **서버를 여러 대로 나눌 수 없습니다.** DB가 파일 하나입니다.
- **로그인 잠금 횟수는 서버를 다시 켜면 처음부터 셉니다.**
- **플러그인은 서버와 같은 권한으로 돕니다.** 믿을 수 있는 플러그인만 넣습니다.

## 점검표

- [ ] 예제 플러그인(`example`)이 빠져 있고 메뉴에 예제가 없음
- [ ] 실행 파일을 Ubuntu 18.04 컨테이너에서 만들었고, `sha256sum`이 만든 곳과 같음
- [ ] `JWT_SECRET`을 서버와 백업이 아닌 안전한 곳에도 보관함
- [ ] `WorkingDirectory`와 `YEOLLIN_STORAGE_DIR`이 절대 경로임
- [ ] 다른 디스크가 있으면 `YEOLLIN_BACKUP_DIR`이 그 디스크이고, 다른 서버와 함께 쓰지 않음
- [ ] `YEOLLIN_DEV_PROXY`가 없고, 앱에 `docs_url`과 `redoc_url`이 없음
- [ ] `YEOLLIN_ADMIN_PASSWORD`를 썼으면 지우고 다시 켬
- [ ] HTTPS로만 열리고, 서버의 포트는 바깥에서 열리지 않음
- [ ] **접속 보안**에 나오는 내 주소가 실제 주소와 같음
- [ ] 50MB 문서가 올라감
- [ ] 관리자가 두 명 이상이고 2단계 인증을 연결함
- [ ] 백업을 한 번 만들고, 그 백업으로 되돌려 봄
- [ ] 서버를 껐다 켜도 저절로 다시 켜짐
- [ ] PC와 휴대폰으로 화면을 직접 봄
