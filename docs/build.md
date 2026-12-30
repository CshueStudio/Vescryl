# 소스 빌드와 배포

## 빌드 환경

Linux x86-64에서 JDK 25, Python 3.11 이상, curl, Rust stable과 MinGW-w64를 사용합니다. Ubuntu에서 JDK와 rustup을 준비한 뒤 저장소 루트에서 다음 명령을 실행합니다.

```sh
sudo apt-get update
sudo apt-get install -y curl python3 gcc-mingw-w64-x86-64
rustup target add x86_64-pc-windows-gnu
gcc_lib=$(dirname "$(x86_64-w64-mingw32-gcc -print-file-name=libgcc.a)")
mingw_lib=$(dirname "$(x86_64-w64-mingw32-gcc -print-file-name=dllcrt2.o)")
flags="-Clinker=rust-lld -Clinker-flavor=ld.lld -Lnative=$gcc_lib -Lnative=$mingw_lib"
flags="$flags -Clink-arg=$mingw_lib/dllcrt2.o -Clink-arg=$gcc_lib/crtbegin.o -Clink-arg=$gcc_lib/crtend.o"
export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_RUSTFLAGS="$flags"
python3 build.py
cd dist
sha256sum --check SHA256SUMS
```

`build.py`는 `dependencies.lock`에 기록된 외부 파일을 `build/deps`에 내려받고 SHA-256을 확인합니다. Minecraft 클라이언트와 외부 모드는 컴파일에만 사용합니다. 지형 처리와 셰이더 렌더링을 담당하는 두 Rust 라이브러리는 각각 Linux x86-64용 `.so`와 Windows x86-64용 `.dll`로 빌드합니다. Windows용 DLL은 Rust에 포함된 LLD로 링크합니다. 위 설정은 일부 MinGW 버전에서 Windows가 DLL을 로드할 때 스레드별 데이터 주소를 잘못 바꾸는 문제를 방지합니다. 각 패키지의 `Cargo.lock`에 의존성 버전이 고정되어 있습니다.

결과물은 `dist`의 로더별 JAR 세 개와 `SHA256SUMS`입니다. 각 JAR에는 두 운영체제용 라이브러리 네 개가 포함됩니다. 셰이더 팩은 사용자가 따로 설치합니다. JAR 이름에는 로더, Minecraft 버전, Vescryl 버전이 순서대로 들어갑니다.

## 릴리스

1. 루트와 `shader`의 `Cargo.toml`에서 패키지 버전을 함께 변경하고 두 `Cargo.lock`을 갱신합니다.
2. `docs/README.md`의 다운로드 링크와 `docs/release.md`의 배포 안내를 갱신합니다. `cp docs/README.md README.md`로 메인 문서와 맞춥니다.
3. 변경을 `main`에 반영하고 해당 커밋에 `v`로 시작하는 버전 태그를 만들어 원격 저장소에 푸시합니다.
4. [GitHub Actions](https://github.com/CshueStudio/Vescryl/actions/workflows/release.yml)가 태그와 패키지 버전, 두 README의 일치 여부를 확인하고 [GitHub Releases](https://github.com/CshueStudio/Vescryl/releases)에 JAR과 체크섬을 게시합니다.

브랜치를 선택해 워크플로를 수동 실행하면 빌드 결과를 3일간 보관합니다. 태그에서 실행하면 해당 버전의 릴리스를 게시합니다.
