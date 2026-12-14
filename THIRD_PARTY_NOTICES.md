# Third-Party Notices & Open-Source References

## Design & UX Reference

- **Keka** (https://github.com/aonez/Keka) — GPL-3.0
  - 참고 범위: macOS 압축 유틸리티 기능 구성(압축 단계 0/1/3/5/7/9, macOS 리소스 포크 및 메타 파일 제외 목록, 중복 파일명 자동 번호 부여, ZipCrypto 기본값 정책)
  - 구현 방식: Keka 소스 코드 미복사, Rust 기반 단독 신규 구현

## Direct Open-Source Dependencies

| Crate | Version | License | Repository |
|---|---|---|---|
| `eframe` (egui) | 0.37 | MIT OR Apache-2.0 | https://github.com/emilk/egui |
| `winit` | 0.30 | Apache-2.0 | https://github.com/rust-windowing/winit |
| `zip` | 9.9.0 | MIT | https://github.com/zip-rs/zip2 |
| `sevenz-rust2` | 0.27 | Apache-2.0 | https://github.com/hasenbanck/sevenz-rust |
| `unrar` / `unrar_sys` | 0.5 | MIT OR Apache-2.0 (RARLAB UnRAR 라이선스 별도 적용) | https://github.com/muja/unrar.rs |
| `tar` | 0.4 | MIT OR Apache-2.0 | https://github.com/composefs/tar-rs |
| `flate2` | 1 | MIT OR Apache-2.0 | https://github.com/rust-lang/flate2-rs |
| `bzip2` | 0.6 | MIT OR Apache-2.0 | https://github.com/trifectatechfoundation/bzip2-rs |
| `liblzma` | 0.4 | MIT OR Apache-2.0 | https://github.com/portable-network-archive/liblzma-rs |
| `unicode-normalization` | 0.1 | (MIT OR Apache-2.0) AND Unicode-3.0 | https://github.com/unicode-rs/unicode-normalization |
| `encoding_rs` | 0.8 | (Apache-2.0 OR MIT) AND BSD-3-Clause | https://github.com/hsivonen/encoding_rs |
| `rfd` | 0.18 | MIT | https://github.com/PolyMeilex/rfd |
| `serde` / `serde_json` | 1 | MIT OR Apache-2.0 | https://github.com/serde-rs/serde |
| `image` | 0.25 | MIT OR Apache-2.0 | https://github.com/image-rs/image |
| `libc` | 0.2 | MIT OR Apache-2.0 | https://github.com/rust-lang/libc |

## RAR Extraction License Note

- `unrar` 크레이트는 RAR 해제 전용 RARLAB UnRAR 소스 코드(`unrar_sys`) 내장
- RARLAB UnRAR 라이선스 조건에 따라 RAR 압축 알고리즘 역공학 및 RAR 생성 기능 구현 금지
- 본 프로젝트는 RAR 해제 기능만 사용
