# Minecraft 26.3에서 Rust로 셰이더팩 실행하기

실측 기록 (`results-shader/checks.json`) · DepthField.zip (`results-shader/DepthField.zip`) · [Rust 렌더러](../shader/src/lib.rs) · [실행 및 검증 코드](check_shaders.py)

**일반적인 화면 후처리는 Rust 쪽에서 처리할 수 있다.** 이 실험에서 Java는 월드 렌더링이 끝나고 손과 HUD를 그리기 전의 시점에 게임의 색상·깊이 텍스처 ID와 가로·세로 크기, 검증 플래그를 전달한다. 그래픽 작업은 게임의 렌더 스레드와 OpenGL 컨텍스트에서 실행된다. 픽셀 계산은 GPU가 GLSL로 수행한다.

## 검증 결과

Minecraft 26.3, Fabric Loader 0.20.1, OpenJDK 25, Linux, Core i5-12400F, RTX 3060 Ti, OpenGL, 1920×1080, 시야 거리 10청크에서 확인했다. 각 ZIP은 별도의 게임 프로세스에서 열었다. 아래 네 실행에는 Sodium과 Iris가 없다.

| 팩 | 실행 단계 | RGB가 달라진 픽셀 수 | 측정 프레임 | 연결부 Java 힙 할당 | JVM GC |
|---|---|---:|---:|---:|---:|
| DepthField.zip | composite → composite1 → final | 2,068,369 | 7,453 | 0 B | 1회 |
| filterlite-shaders.zip | final | 2,073,581 | 8,939 | 0 B | 0회 |
| saturation-test3.zip | composite | 2,071,613 | 8,692 | 0 B | 1회 |
| Forest.zip | final | 2,067,315 | 8,164 | 0 B | 1회 |

**33,248프레임에서 월드 렌더 횟수와 셰이더 호출 횟수가 일치했다.** 셰이더 연결 구간에서 측정한 Java 힙 할당량의 합은 0 B였다. 같은 시간 동안 네 JVM의 GC는 총 3회, 수집 시간 합계는 102ms였다. 이 시간은 프레임 정지 시간과 다를 수 있다.

[FilterLite 1.0.0](https://modrinth.com/shader/filterlite-shaders/version/DdIz6ajK)와 [SaturationTest3 V1.1](https://modrinth.com/shader/saturation-test3/version/LBcm1uLr)은 제작자가 배포한 ZIP을 수정 없이 사용했다. 입력 파일의 SHA-512와 게임 디렉터리에 복사한 ZIP의 바이트 일치를 확인했다. 기본 설정만 시험했다. 소스는 로딩할 때 메모리에서 변환된다. Forest (`results-v4/Forest.zip`)는 기존 실험 팩이고 [DepthField 소스](../shader/example/shaders/composite.fsh)는 이번 검증을 위해 작성했다.

DepthField는 깊이 차이로 윤곽을 어둡게 하고, 주변 색상으로 선명도를 조절한 다음, 색온도와 비네팅을 적용한다. 한 프레임에서 직전 단계와 비교해 각각 107,792개, 893,401개, 2,049,779개 픽셀의 RGB가 바뀌었다. 동일한 픽셀이 여러 단계에서 바뀔 수 있다. 원본 장면과 최종 화면의 차이가 위 표의 값이다. 원본 깊이 범위는 0~0.005141165였다. 이 값은 게임의 깊이 텍스처 원본이며 선형 거리로 환산하지 않았다.

같은 DepthField ZIP을 [Sodium 0.9.4](https://modrinth.com/mod/sodium/version/WpLMZKBh)와 [Iris 1.12.3](https://modrinth.com/mod/iris/version/fvZhQOqk)에서도 열었다. 측정 직전과 직후 Iris API로 팩 이름과 활성 상태를 확인했다. 다섯 실행 모두 기본 효과 minecraft:end_of_frame을 찾을 수 없다는 경고가 있었다. Iris에서는 armor_translucent 중복 등록 경고도 있었다. 각 경고가 화면에 미친 영향이나 픽셀 단위의 일치 여부는 검증하지 않았다.

약 8초 예열 중 한 프레임에서 원본, 깊이, 각 단계 출력, 최종 출력을 읽어 검사했다. 예열 뒤 고정 시점 2초와 청크 재빌드 4초 동안에는 별도 화면 읽기 없이 월드 렌더 수, 셰이더 호출 수, Java 힙 할당량을 기록했다. 네 번의 재빌드 요청과 실제 메시 생성·업로드 완료도 확인했다. 이번 검사는 고정된 카메라에서의 호환성 검증이다. 비행 성능이나 두 렌더러의 FPS 차이는 [이전 실험](RESULTS-flight.md)에서 다뤘다.

## Java와 Rust의 역할

- [Fabric Mixin](src/vescryl/mixin/ShaderHook.java)이 게임의 렌더 시점에 진입하고 종료할 때 자원을 반환한다. [Java 연결부](src/vescryl/RustShader.java)는 셰이더 전체를 월드 프레임당 한 번의 [JNI 호출](https://docs.oracle.com/en/java/javase/25/docs/specs/jni/intro.html)로 실행한다. JNI로 불러오는 Rust 공유 라이브러리는 네이티브 코드다. 별도 클라이언트나 외부 렌더러 프로세스를 실행하지 않는다.
- [Rust 로더](../shader/src/pack.rs)는 ZIP에서 필요한 소스를 읽고 include를 확장하며 구형 GLSL 표현을 변환한다. [프로그램 관리 코드](../shader/src/program.rs)는 활성 입력을 확인하고 위치를 캐시한다. 렌더러는 최대 두 장의 RGBA16F 텍스처를 번갈아 쓰고 마지막 결과를 원래 색상 버퍼에 복사한다. 화면 크기가 바뀌면 중간 버퍼를 다시 만든다. [OpenGL 상태 복원](../shader/src/state.rs)은 게임이 사용하던 프로그램, VAO, 뷰포트, 프레임버퍼와 텍스처 바인딩 등을 돌려놓는다.
- Java 힙 카운터는 [ThreadMXBean](https://docs.oracle.com/en/java/javase/25/docs/api/jdk.management/com/sun/management/ThreadMXBean.html)의 근삿값이다. 렌더 스레드에서 텍스처를 조회하기 직전부터 JNI 반환 직후까지만 측정한다. Mixin 진입, 초기화, 예열, 다른 모드, Java의 다른 스레드, 드라이버와 Rust 메모리 및 VRAM은 범위 밖이다. JVM 전체 GC 횟수는 같은 시간대의 독립 지표다.
- 이미 전달되는 텍스처와 숫자만으로 가능한 후처리 개선은 Rust 또는 GLSL 쪽에서 계속할 수 있다. Java가 호출 전 생성한 객체의 할당을 줄이려면 그 생성 지점도 바꿔야 한다. 예를 들어 기존 [드로우 명령 재사용](src/vescryl/mixin/DrawHook.java)은 게임이 객체를 만드는 위치에서 처리하며, 새로운 블록 재질 ID나 카메라 행렬을 셰이더에 제공하려면 게임 쪽 연결도 넓혀야 한다.

## 지원 범위

[Iris의 composite 단계](https://shaders.properties/current/reference/programs/composite/)에 맞춰 composite, composite1~99를 숫자 순서로 실행하고 final이 있으면 마지막에 실행한다. 최대 16개 단계, 각 단계별 vsh·fsh 쌍, 단일 색상 출력, 기본 GLSL 옵션, 루트·상대 경로 include를 지원한다. 사용할 수 있는 입력은 colortex0 또는 gcolor, depthtex0, viewWidth, viewHeight, aspectRatio, frameTime, frameTimeCounter, frameCounter다. 깊이는 현재 월드의 주 깊이 버퍼를 그대로 전달한다. Iris와 화면 구성이 다른 경우 깊이의 의미도 달라질 수 있다.

[Complementary Reimagined r5.10.1](https://modrinth.com/shader/complementary-reimagined/version/fokAwHpM)은 독립 로더 검사에서 사용자 정의 셰이더 속성이 필요해 거부됐다. 지형·엔티티별 G-buffer, 여러 색상 출력, 그림자 맵, 프레임 간 이력, 옵션 UI와 사용자 정의 유니폼은 아직 지원하지 않는다. 이 팩을 실행한 [기존 Iris 연동 경로](METHOD-flight.md)는 Sodium과 Iris를 사용하며 자동 전환은 구현하지 않았다. 다음 호환성 목표는 같은 장면에서 지형 재질과 법선, 깊이를 별도 버퍼에 담고 Iris 출력과 비교하는 것이다.

## 재현

[기존 개발 환경](METHOD-flight.md)과 수락된 개발 서버 EULA 파일이 필요하다. 실험 프로젝트 루트에서 실행한다. 아래 명령은 공개 팩 두 개를 개발용 캐시에 받는다. Iris 교차 검사를 하려면 기존 문서의 Sodium 0.9.4와 Iris 1.12.3도 준비한다. 게임과 외부 모드, 공개 팩은 소스 묶음에 포함하지 않는다.

```sh
cargo fetch --locked
cargo fetch --locked --manifest-path shader/Cargo.toml
cargo test --release --locked --offline --manifest-path shader/Cargo.toml
mkdir -p build/mc/shader-lab
curl -fL 'https://cdn.modrinth.com/data/8dVpKI8t/versions/DdIz6ajK/FilterLite%20Shaders.zip' -o build/mc/shader-lab/filterlite-shaders.zip
curl -fL 'https://cdn.modrinth.com/data/ttqhlVxf/versions/LBcm1uLr/SaturationTest3%20V1.1.zip' -o build/mc/shader-lab/saturation-test3.zip
python3 game/check_shaders.py --prefix pack01 --iris --eula ../cshue-framework/dev/server/run/eula.txt
python3 game/check_shaders.py --prefix pack01 --iris --verify-only
```

기존의 Complementary ZIP도 준비한 경우 Rust 테스트에 `-- --include-ignored`를 추가하면 거부 동작까지 검사한다. Iris 확인을 생략하려면 두 Python 명령에서 `--iris`를 뺀다. 실행마다 새로운 접두어를 사용한다. 검증된 수치는 `build/mc/pack01-verified.json`에 저장된다. 이 코드는 Linux OpenGL 개발 환경에서 격리된 로컬 서버와 숨겨진 클라이언트를 실행하는 실험용 코드다. Forge, NeoForge, Vulkan, 다른 GPU 및 실사용 모드팩 조합은 검증하지 않았다.
