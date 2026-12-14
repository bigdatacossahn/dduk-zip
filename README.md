<p align="center">
  <img src="docs/icon.png" width="96" alt="뚝딱 압축 아이콘" />
</p>

<h1 align="center">뚝딱 압축 (dduk-zip)</h1>

<p align="center">
  macOS 기본 압축 파일의 Windows 한글 파일명 깨짐·파일 미표시 문제 해결용 로컬 압축 도구
</p>

<p align="center">
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-MIT-blue.svg" alt="License: MIT" /></a>
  <img src="https://img.shields.io/badge/Platform-macOS%2011%2B%20(Apple%20Silicon%20%2F%20Intel)-black" alt="Platform: macOS 11+" />
  <img src="https://img.shields.io/badge/Language-Rust-orange" alt="Language: Rust" />
</p>

---

## 개발 목적

- macOS 기본 압축(Finder `압축`)으로 생성한 ZIP 파일의 Windows 해제 오류 방지
- Windows 환경 한글 파일명 깨짐(자소 분리) 및 파일 미표시·열기 실패 제거
- 광고·업데이트 확인·네트워크 통신 없는 완전 로컬 실행

## macOS 기본 압축의 Windows 호환성 문제 및 해결 방식

| 문제 현상 (Windows 해제 시) | 발생 원인 (macOS 기본 압축) | 뚝딱 압축 처리 방식 |
|---|---|---|
| 한글 파일명 자소 분리·깨짐 (`ㅎㅏㄴㄱㅡㄹ.txt`) | macOS NFD(분해형) 유니코드 파일명 그대로 저장 | 모든 파일명 Unicode NFC(완성형) 자동 정규화 + ZIP UTF-8 플래그 기록 |
| 파일 미표시 또는 해제 오류 (`파일을 찾을 수 없음`) | Windows 금지 문자(`\ : * ? " < > \|`), 끝 공백·마침표, 예약어(`CON`, `NUL` 등) 포함 | 금지 문자 `_` 치환, 끝 공백·마침표 제거, 예약어 앞 `_` 자동 부여 |
| 불필요한 유령 파일 생성 | `__MACOSX`, `._*`, `.DS_Store` 등 macOS 메타 파일 혼입 | 압축·해제 시 macOS 전용 메타 파일 13종 패턴 자동 제외 |
| Windows 제작 ZIP의 한글 깨짐 (macOS 해제 시) | Windows 구형 ZIP의 CP949/EUC-KR 인코딩 파일명 | UTF-8 우선 디코딩 후 실패 시 CP949/EUC-KR 자동 복원 |

## 스크린샷

| 압축하기 | 풀기 | 설정 |
|---|---|---|
| <img src="docs/screenshots/compress.png" width="260" alt="압축하기 화면" /> | <img src="docs/screenshots/extract.png" width="260" alt="풀기 화면" /> | <img src="docs/screenshots/settings.png" width="260" alt="설정 화면" /> |

## 주요 기능

- **압축 생성**: `ZIP`, `7Z`, `TAR`, `TAR.GZ`, `TAR.BZ2`, `TAR.XZ` (압축 단계 0~9 선택)
- **압축 해제**: `ZIP`, `7Z`, `RAR`, `TAR`, `TAR.GZ`, `TAR.BZ2`, `TAR.XZ`, `GZ`, `BZ2`, `XZ`, `ZIPX`, `CBZ`
- **암호화**:
  - `ZIP`: Windows 탐색기 호환 ZipCrypto 기본 적용, AES-256 선택 가능
  - `7Z`: AES-256 암호화 및 파일명 헤더 암호화 선택 가능
- **Finder 우클릭 빠른 동작**: `뚝딱 압축하기`, `뚝딱 여기에 풀기` 원클릭 등록·해제
- **안전한 해제**: 경로 탈출(`../`, 절대 경로, 드라이브 문자, 심볼릭 링크) 차단 및 중복 이름 자동 번호 부여(`이름 2`)
- **후처리 옵션**: 완료 후 Finder 표시, 원본 휴지통 이동, 완료 알림음, 항목별 개별 압축
- **개인정보 보호**: 광고 없음, 텔레메트리 없음, 외부 네트워크 연결 없음

## 시스템 요구 사항

- macOS 11(Big Sur) 이상 (Apple Silicon / Intel Universal 지원)
- 소스 빌드 시: Rust 툴체인(`cargo`, `rustc`) 및 Xcode Command Line Tools

## 빌드 및 실행

### 1. 개발 실행 및 테스트

```zsh
cargo test
cargo run --release
```

### 2. Universal `.app` / `.dmg` / `.zip` 패키징

```zsh
rustup target add aarch64-apple-darwin x86_64-apple-darwin
./scripts/package.sh
```

- 출력 위치: `dist/뚝딱 압축-<version>.dmg`, `dist/뚝딱 압축-<version>.zip`, `dist/설치 방법.txt`
- `otool -L` 검사로 macOS 기본 시스템 라이브러리 외 외부 의존성 없음 검증

### 3. Finder 우클릭 메뉴 등록 절차

1. `뚝딱 압축.app`을 `/Applications`(응용 프로그램) 폴더로 이동
2. 최초 1회 앱 우클릭 후 **열기** 실행 (미서명 앱 실행 허용)
3. 앱 **설정** 탭에서 **오른쪽 클릭 메뉴에 등록** 클릭
4. **Finder 다시 시작** 클릭
5. Finder에서 파일 우클릭 > **빠른 동작** > `뚝딱 압축하기` / `뚝딱 여기에 풀기` 실행

### 4. CLI 사용법

```zsh
dduk-zip                                       # GUI 창 실행
dduk-zip --compress <파일...>                  # 백그라운드 압축 실행
dduk-zip --extract <압축파일...>               # 백그라운드 해제 실행
dduk-zip --make-icon <out.png>                 # 1024px 앱 아이콘 PNG 생성
dduk-zip --screenshot <out.png> --tab compress # 탭 화면 캡처 (compress | extract | settings)
```

## 프로젝트 구조

```text
.
├── Cargo.toml                  # 패키지 메타데이터 및 의존성 정의
├── LICENSE                     # MIT 라이선스 전문
├── THIRD_PARTY_NOTICES.md      # 오픈소스 참고 및 크레이트 라이선스 고지
├── docs/
│   ├── icon.png                # 앱 아이콘
│   └── screenshots/            # UI 스크린샷 (compress, extract, settings)
├── scripts/
│   └── package.sh              # Universal macOS 앱 번들·DMG·ZIP 빌드 스크립트
└── src/
    ├── main.rs                 # CLI 분기 및 GUI 진입점
    ├── settings.rs             # 압축 형식·단계·사용자 설정 JSON 영속화
    ├── jobs.rs                 # 작업 계획, 워커 스레드 실행, 헤드리스 모드
    ├── archive/
    │   ├── mod.rs              # 진행률, 오류 타입, 경로 유틸리티, 통합 테스트
    │   ├── names.rs            # NFD→NFC 정규화, Windows 금지 문자 치환, macOS 메타 필터, CP949 디코딩
    │   ├── compress.rs         # ZIP, 7Z, TAR 계열 압축 라이터
    │   └── extract.rs          # 매직 바이트 포맷 판별 및 압축 해제 리더
    ├── platform/
    │   ├── mod.rs              # Finder 표시, 휴지통 이동, 알림음, osascript 대화상자
    │   └── services.rs         # Finder 빠른 동작(.workflow) 생성 및 pbs 등록
    └── ui/
        ├── mod.rs              # 메인 창, 탭(압축하기·풀기·설정), 작업 목록 UI
        ├── widgets.rs          # 테마 팔레트, 폰트 설정, 커스텀 위젯
        └── icon.rs             # 1024px 앱 아이콘 프로시저럴 렌더러
```

## 오픈소스 참고 및 라이선스 고지

- **기능·UX 참고**: [Keka](https://github.com/aonez/Keka) (GPL-3.0) — 압축 단계 프리셋(0/1/3/5/7/9), macOS 메타 파일 제외 규칙, 중복 파일명 자동 번호 부여 개념 참고 (소스 코드 미복사, Rust 단독 구현)
- **주요 오픈소스 크레이트**:
  - UI: [`eframe` / `egui`](https://github.com/emilk/egui), [`winit`](https://github.com/rust-windowing/winit), [`rfd`](https://github.com/PolyMeilex/rfd), [`image`](https://github.com/image-rs/image)
  - 압축·해제: [`zip`](https://github.com/zip-rs/zip2), [`sevenz-rust2`](https://github.com/hasenbanck/sevenz-rust), [`unrar`](https://github.com/muja/unrar.rs) (RAR 해제 전용), [`tar`](https://github.com/composefs/tar-rs), [`flate2`](https://github.com/rust-lang/flate2-rs), [`bzip2`](https://github.com/trifectatechfoundation/bzip2-rs), [`liblzma`](https://github.com/portable-network-archive/liblzma-rs)
  - 인코딩·정규화: [`unicode-normalization`](https://github.com/unicode-rs/unicode-normalization), [`encoding_rs`](https://github.com/hsivonen/encoding_rs)
  - 직렬화·시스템: [`serde` / `serde_json`](https://github.com/serde-rs/serde), [`libc`](https://github.com/rust-lang/libc)
- 전체 버전 및 라이선스 상세 내역: [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)

## 라이선스

- 본 프로젝트 소스 코드: [MIT License](LICENSE)
- RAR 해제 기능은 `unrar` 크레이트 내 RARLAB UnRAR 라이브러리 라이선스 별도 적용
