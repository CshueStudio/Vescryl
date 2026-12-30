# Complementary HIGH 독립판 실험 방법

[결과와 해석](RESULTS-high.md) · [실행기](run.py) · [검증기](verify_flight.py)

이 코드는 Minecraft 26.3과 Fabric을 사용하는 Linux OpenGL 실험판이다. 시험 대상은 오버월드 숲 상공의 1인칭 관전자 비행이다. 전용 실험 서버를 로컬에서 열고, 숨겨진 클라이언트 창에서 실행한 뒤 종료한다. 일반 플레이 프로필에 넣는 배포용 JAR는 제공하지 않는다.

## 여섯 변경 사항

| 항목 | 독립판에서 실행한 코드 | 현재 범위 |
|---|---|---|
| G-buffer | [메시 변환](../shader/src/high/mesh.rs)과 [텍스처 할당](../shader/src/high/targets.rs) | 지형 색상, 깊이, 표면 재질, 법선. 반투명 지형은 별도 패스로 처리 |
| 그림자 | [렌더 순서](../shader/src/high/mod.rs)에서 팩의 shadow 프로그램 실행 | 2048×2048 그림자 맵과 두 색상 출력. 불투명 지형을 처리한 직후의 깊이도 보존 |
| 다중 렌더 타깃 | [패스별 출력](../shader/src/high/programs.rs)과 [텍스처 교체](../shader/src/high/mod.rs) | 지형 0·6·4, deferred1 0·5·4, 물 0·3. 반사 버퍼는 960×540. 합성 단계마다 출력한 버퍼만 교체 |
| 유니폼과 옵션 | [팩 전처리](high_pack.py)와 [활성 입력 바인딩](../shader/src/high/inputs.rs) | HIGH 기본값, 텍스처, 화면 크기, 프레임 시간, 현재·이전 카메라, 태양·그림자 행렬. 맑은 낮과 오버월드에 고정한 값이 있음 |
| 독립 실행 | [렌더러](../shader/src/high/mod.rs)와 [Minecraft 연결부](src/vescryl/High.java) | 해당 버전의 Complementary Reimagined를 Sodium과 Iris 없이 실행. 기존 [V6 후처리 로더](SHADERS.md)는 별도로 유지 |
| Java 할당 경로 이전 | [Java 명령 목록 교체](src/vescryl/mixin/NativeListHook.java), [기존 지형 그리기 차단](src/vescryl/mixin/NativeGroupHook.java), [Rust 드로우 목록](../shader/src/high/mesh.rs) | 월드의 보이는 섹션을 전달하고 Rust가 그릴 지형과 그림자 목록을 재사용. 개별 드로우마다 JNI를 호출하지 않음 |

### ZIP에서 화면까지

[Complementary Reimagined r5.10.1](https://modrinth.com/shader/complementary-reimagined/version/fokAwHpM) 원본 ZIP과 체크섬을 두 구성에서 대조한다. 개발용 실행기가 원본 팩에서 HIGH 설정을 확인하고 셰이더 파일 참조와 전처리 조건을 해석한다. 고정된 버전의 소스만 C 전처기와 함께 사용한다. 생성한 캐시는 실험 디렉터리에 남고 소스 묶음에서는 제외한다. 런타임 Rust 라이브러리는 이 캐시를 읽고 구형 GLSL 입력·출력과 알파 테스트를 OpenGL 코어 프로필에 맞게 변환한다. 지원하는 프로그램 목록과 출력 크기는 이 버전의 기본 프로필에 맞춰 지정했다.

독립판은 GLSL 내부에서 Iris 계열 코드 경로를 선택하는 호환 매크로를 정의한다. 실제 로드된 모드는 별도로 점검한다. 독립판의 로그에 Sodium 또는 Iris 모드가 나타나면 검증을 중단한다. 비교군은 [Sodium 0.9.4](https://modrinth.com/mod/sodium/version/WpLMZKBh)와 [Iris 1.12.3](https://modrinth.com/mod/iris/version/fvZhQOqk)를 로드하고 HIGH 기본값의 사용자 변경 수가 0인지 확인한다. 비행 전후 두 번 Iris API로 활성 팩 이름을 검사한다. 비교군에는 기존 연동판의 Rust 메모리 풀과 동적 업로드 제한을 적용하지 않는다.

독립판은 shadow → gbuffers_skybasic → gbuffers_terrain → deferred1 → gbuffers_water → composite → composite1 → composite4 → composite5 → composite6 → composite7 → final 순서로 실행한다. 원본 팩의 노이즈와 구름 텍스처, Minecraft의 블록 아틀라스를 사용한다. [별도 AO 처리](src/vescryl/mixin/SeparateAoHook.java)는 지형의 주변광 차폐 값을 정점의 알파 채널로 전달한다. [방향광 처리](src/vescryl/mixin/SeparateLightHook.java)는 청크 컴파일 중 원래 색상에 방향별 명암이 중복 적용되는 현상을 줄인다.

청크 작업 스레드는 게임의 직접 버퍼를 읽어 Rust에서 정점 노멀, 접선, UV 중심과 재질 데이터를 만든다. [기존 지형 업로드 경로](src/vescryl/Pipeline.java)에는 Minecraft의 메시 상태와 수명을 유지하는 작업이 남아 있다. 그 위에 Rust용 정점 버퍼도 생성하므로 중복 전송과 VRAM 비용이 생긴다. 게임 프레임마다 Java가 카메라와 섹션 키 목록을 재사용하는 버퍼에 쓰고 셰이더 렌더러를 한 번 호출한다. 메시를 전달하는 청크별 호출은 별도다. 렌더링 후에는 [그래픽 상태](../shader/src/high/guard.rs)를 복원한다.

### 범위와 남은 차이

- 독립판의 그림자 캐시는 현재까지 컴파일한 지형을 사용한다. Iris가 별도로 수집할 수 있는 화면 밖의 모든 그림자 캐스터와 동일하다는 보장은 없다. 블록 엔티티와 엔티티에 팩 고유 그림자·재질 패스를 적용하지 않았다. 일반 엔티티는 게임에서 그린 색상과 깊이를 합성한다.
- 재질은 블록 상태 규칙과 면 중심에 따라 결정한다. 일부 복잡한 형상, 겹친 투명 표면의 정렬, 물과 나뭇잎의 경계에서 차이가 날 수 있다. 차원 전환, 비·눈, 시간 변화, 생물군계 전환, 손과 장비, 셰이더 옵션 UI와 임의의 프로필 변경은 지원 범위 밖이다.
- 두 구성에서 기본 효과 minecraft:end_of_frame을 찾지 못했다는 경고가 있었다. Iris에서 BIOME_ICE_CAVES 해석 실패 및 stone_slab의 variant 속성 경고가 있었다. 이 경고가 결과에 미친 영향은 분리하지 못했다.
- 게임은 Java에서 실행된다. Rust 부분은 JVM에서 불러오는 네이티브 공유 라이브러리다. Java 생명주기, 모드 이벤트, GC는 남아 있다. Forge, NeoForge, Vulkan과 대형 모드팩에 대한 결과로 확대할 수 없다.

## 측정과 판정

[비행 코드](src/vescryl/Flight.java)는 각 실행에 새로운 JVM과 게임 디렉터리를 사용한다. 카메라가 월드에 들어오면 약 12초 예열한다. 독립판은 예열 중 한 번 깊이, 재질, 법선과 그림자 버퍼에서 비어 있지 않은 픽셀 수를 확인하고, 두 구성 모두 비행 직전에 최종 화면을 검사한다. 화면 읽기는 비행 기록 구간 밖에서 수행한다. 검증 이미지의 채널별 절대 차이 평균은 8비트 RGB 공간에서 계산한다. 전체 경로의 시각적 일치도는 측정하지 않았다.

비행 경로 (`results-high/path.csv.gz`)는 시드 777의 로컬 서버에서 플레이어를 시작점에 배치한 뒤 매 틱 실제 관전자 이동과 시선 회전을 적용한다. 청크 수신과 해제, 메시 생성, 카메라 보간은 켜져 있다. 한 번에 두 바퀴, 960틱, 1,216.896블록이다. 월드 상태와 시간은 서버에서 고정한다. 클라이언트는 1920×1080, 렌더 거리 10청크, 시뮬레이션 거리 5청크, VSync 끔, 초기 힙 2GiB와 최대 힙 4GiB로 실행한다.

순서는 독립판 → Sodium + Iris → Sodium + Iris → 독립판 → 독립판 → Sodium + Iris다. 독립판의 각 프레임에서 지형과 그림자 드로우가 모두 발생해야 한다. 총 프레임 수와 월드 렌더 수, 독립판의 기본 지형 대체 횟수, 실제 렌더 횟수를 대조한다. 플레이어 소재 청크 누락과 요청한 메시의 부재를 따로 집계한다. 이 검사는 보이는 섹션의 개수가 두 렌더러에서 같다는 뜻은 아니다.

하위 FPS 계산에는 각 프레임의 시간 (`results-high/frames.csv.gz`)을 사용한다. 실행당 전체 프레임 수에 1% 또는 0.1%를 곱한 뒤 올림하여 표본 수를 정한다. 가장 긴 프레임 시간을 그 수만큼 뽑고, 나노초 단위 평균으로 10억을 나눈다. 평균 FPS는 전체 프레임 수를 전체 측정 시간으로 나눈 값이다. 실행별 결과를 계산하고 구성별로 각 지표의 중앙값을 낸다. GC 구간이나 외부 부하가 높은 프레임을 제외하지 않는다.

[부하 측정기](observe.py)는 약 1초 간격으로 시스템 CPU에서 해당 게임 JVM 사용분을 뺀 점유율과 전체 GPU 사용률을 기록한다. 외부 CPU에는 서버와 다른 앱이 포함된다. Java 힙 할당량은 ThreadMXBean의 근삿값으로 메인 스레드만 반영한다. Rust와 드라이버 할당, 다른 Java 스레드와 GPU 메모리는 포함하지 않는다. JVM 관리 빈의 수집 시간은 프레임별 정지 시간과 다를 수 있다.

## 재현

[기존 개발 환경과 모드 파일 준비](METHOD-flight.md)에 이어 실험 프로젝트 루트에서 다음 명령을 실행한다. 개발용 Loom 클래스 경로, JDK 25, Fabric, Linux X11, OpenGL 4.5 기능을 지원하는 드라이버가 필요하다. 실험 장비의 NVIDIA 드라이버는 게임에서 OpenGL 3.3 컨텍스트를 보고하면서 필요한 확장과 GLSL 4.50을 지원했다. C 전처기 cpp, Python psutil과 Pillow, nvidia-smi, Rust 도구 모음이 필요하다. 별도 프로그램 연결 테스트에는 libglfw.so.3도 사용한다. 접두어는 실행마다 바꾼다.

```sh
cargo fetch --locked
cargo fetch --locked --manifest-path shader/Cargo.toml
python3 game/high_pack.py
cargo test --locked --offline --release
cargo test --locked --offline --release --manifest-path shader/Cargo.toml -- --include-ignored
LAB_CHECK_IMAGE=1 bash game/fly.sh independent-high comp7 ../cshue-framework/dev/server/run/eula.txt
python3 game/high_report.py comp7
python3 game/verify_flight.py game/results-high
python3 game/high_chart.py
```

원본 집계 (`results-high/runs.csv`)와 프로그램 및 하드웨어 로그 (`results-high/renderers.txt`)는 사람이 읽을 수 있게 남겼다. 측정값만 다시 계산할 때는 Python 표준 라이브러리로 위의 verify_flight.py 명령만 실행해도 된다. 검증용 이미지와 외부 셰이더, 모드 파일, 게임 데이터는 배포 묶음에서 제외했다.
