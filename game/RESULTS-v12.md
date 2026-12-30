# V12 셰이더와 모드팩 호환성 검증

원본 화면 비교 (`results-v12/compare.html`) · 지점별 측정값 (`results-v12/scenes.csv`) · 실행별 결과 (`results-v12/clients.csv`) · 모드 파일 버전과 해시 (`results-v12/mods.csv`) · Unbound 모드 블록 시험 화면 (`results-v12/unbound/blocks.png`)

**비행 중 같은 위치 일곱 곳에서 Sodium + Iris와의 RGB 평균 절대 차이가 V11 11.31에서 V12 0.62로 줄었다.** 같은 팩에서 V11과 V12를 각각 새로 실행했다. 모든 비행이 완주했고 공통 모드는 [이전 구성](RESULTS-v11.md)의 178개에서 184개로 늘었다. 겹쳐 그려지던 화면 가장자리 효과를 고친 뒤 밤과 비 오는 장면에서 차이가 크게 줄었다. 여러 변경을 함께 적용해 각각의 기여도는 분리하지 않았다.

## 실제 비행 화면

Minecraft 26.3, Fabric Loader 0.20.1, Fabric API 0.170.0, OpenJDK 25 ZGC, i5-12400F, RTX 3060 Ti 8GB, Linux X11 OpenGL, 1920×1080, 렌더 거리 10청크, 시뮬레이션 거리 5청크. 세 구성에서 동일한 Complementary Reimagined r5.10.1 HIGH를 사용했다. 비교군은 Sodium 0.9.4와 Iris 1.12.3이며 V11과 V12는 둘 다 로드하지 않았다.

로컬 서버의 시뮬레이션을 고정하고 관전자 플레이어가 두 바퀴 1,216.896블록을 이동했다. 각 클라이언트는 한 번씩 실행했다. 비행 중 7개 지점마다 이동을 두 틱 이상 멈춰 카메라가 같은 위치에 놓인 것을 확인했다. 위치마다 RGB 세 채널의 픽셀별 절대 차이를 평균하고 지점별 결과의 산술평균을 냈다. 밝기는 RGB를 8비트 회색조로 환산한 화면 평균이다. 두 수치 모두 0~255 범위다.

| 시점 | V11과 Iris의 RGB 차이 | V12와 Iris의 RGB 차이 | V11 밝기 | V12 밝기 | Iris 밝기 |
|---|---:|---:|---:|---:|---:|
| 정오, 출발 전 | 5.08 | 3.91 | 129.67 | 131.87 | 130.60 |
| 비 시작 | 15.57 | 0.35 | 141.77 | 157.11 | 157.12 |
| 비 | 15.61 | 0.67 | 151.67 | 166.96 | 166.97 |
| 해 질 무렵 | 12.22 | 1.54 | 103.24 | 114.64 | 114.90 |
| 일몰 후 | 9.89 | 0.67 | 34.60 | 43.93 | 44.15 |
| 비 그침 | 8.42 | 0.24 | 30.70 | 38.44 | 38.38 |
| 맑은 밤 | 8.33 | 0.31 | 26.28 | 34.08 | 34.05 |
| 자정 | 9.11 | 0.56 | 23.14 | 32.07 | 32.00 |

정오 화면은 비행 시계 제어를 시작하기 직전 촬영했다. 서버 재시작으로 달의 위상이 V11과 Iris에서는 삭, V12에서는 초승달이었다. 비행 중에는 달의 위상이 모두 보름달로 일치했다. **비행 중 7개 지점에서 차이가 94.53% 감소**했고 정오까지 포함한 8개 화면에서는 10.53에서 1.03으로 90.22% 감소했다. 이 비율은 선택한 장면의 픽셀 차이가 줄어든 정도다. 날씨 입자, 시간에 따른 움직임, 미니맵, HUD도 포함한다. 가장 큰 비행 중 차이는 해 질 무렵 남았다.

촬영과 GL 상태 확인이 렌더 스레드를 멈추므로 이 실행의 프레임 시간은 FPS 비교에 사용하지 않는다. 이전 실험의 성능 우위가 V12에서도 유지되는지는 이번 결과로 판단할 수 없다.

## 수정 사항

- [셰이더팩 설정](high_pack.py)의 vignette와 underwaterOverlay를 읽는다. 팩이 끄도록 지정한 기본 화면 효과만 생략한다. 물속 효과는 코드에 연결했고 실제 잠수 장면은 아직 검증하지 않았다.
- [카메라 입력](src/vescryl/LiveScene.java)과 [Rust 처리](../shader/src/high/climate.rs)에 안개색, 사용자 밝기, 눈 위치의 광량, 달의 위상, 날짜, 구름 높이, 물·용암·가루눈, 야간 투시와 생물군계 값을 연결했다. 강수 반응과 젖음의 반감기를 각각 0.3초, 30초로 적용했다. V12 기록 (`results-v12/v12/evidence.txt`)의 uniforms는 화면 합성 단계에서 읽은 값이다. climate.csv의 rain_factor와 wetness는 이전 시험과 공통인 틱 기준 제어값이다.
- [재질 규칙](src/vescryl/MaterialRules.java)은 네임스페이스와 상태 속성의 이름 및 값을 정확히 구분하고 쉼표로 구분한 후보를 지원한다. [별도 시험](src/vescryl/ContentProbe.java)에서 Fabric으로 lab_probe:stone과 lab_probe:diamond_block을 등록하고 클라이언트 월드에 총 24개 배치했다. 전자는 지정한 다이아몬드 재질 10316, 후자는 별도 규칙이 없어 기본값 0을 얻었다. 바닐라 돌의 값은 10080이었다. Unbound r5.10.1 HIGH (`results-v12/unbound/evidence.txt`)로 480틱 한 바퀴를 완주했다. 이 시험은 서버 월드에 블록을 저장하지 않는다.

## 모드팩

[Azure Visuals 1.6](https://modrinth.com/modpack/azure-visuals/version/YJBilDPI)의 207개 JAR 중 179개를 유지하고 5개를 갱신했다. 변경 목록 (`results-v12/pack.csv`)에 근거와 파일명을 기록했다. Fabric API는 개발 클래스 경로에서 별도로 로드하고 비교군에서만 Sodium과 Iris를 사용했다. 전용 렌더러 부가 모드, 녹화, 프레임 조절, 계정 및 터널 도구 등 나머지 20개는 계속 제외했다.

- **복원한 6개**는 Better Clouds, Bathymetry, MossyLib, Inventory Interactions, Inventory Particles, HDR Mod다. Better Clouds 1.15.2와 Bathymetry 1.0.5에서 이전 Iris 연동 실패와 물 메시 빌드 중 종료가 재발하지 않았다. 개발 모드의 공지 미리보기만 끄고, 아이템 오류가 발생했던 인벤토리 모드의 시험용 갱신은 되돌렸다.
- **HDR Mod**는 SDR로 설정했다. 10비트 GLX 화면을 만들 수 없는 경우에만 [8비트 창으로 재시도](src/vescryl/mixin/SdrWindowHook.java)한다. 실제 HDR 출력은 검증하지 않았다.
- **EMI 3.0.0**을 적용하고 누락된 태그 34개에 [한국어](resources/azure-lang/ko_kr.json)와 [영어](resources/azure-lang/en_us.json) 이름을 추가했다. 레시피 등록 수는 이전 팩 구성에서 3,587개, 이번에는 4,054개였다. 동일한 184개 모드를 사용한 세 구성 모두 4,054개를 등록했다. More Culling 1.9.2와 Fusion 1.3.20은 이전 갱신을 유지했다.
- **초기 설정**으로 FrozenLib와 Presence Footsteps가 필요로 하는 파일과 디렉터리를 준비했다. Enderscape가 없는 이 팩에서만 해당 모드 전용 아이템 모델 한 개를 리소스 필터로 제외했다. 원본 ZIP과 사용자 프로필은 그대로 두었다.

네 실행 모두 비행 중 ERROR, Mixin 적용 실패, 현재 위치 청크 누락은 0건이었다. V11과 V12에서 지형 메시 누락도 없었다. 비행 외 오류 (`results-v12/log-issues.csv`)는 V12에서 11줄이 남았다. ChatPlus 음성 인식 모델, 오프라인 Realms 인증, Amecs 구형 API, FrozenLib 빈 레지스트리, 잘못된 모드 리소스 경로, ModernFix 규칙 및 공기 아이템의 물리 모델 관련 기록이다. Plasmo Voice 2.2.0-beta.4는 클라이언트 로딩만 확인했다. 실제 음성 통화, 각 모드의 모든 기능, 대형 콘텐츠 서버, 다른 차원, Forge와 NeoForge는 검증 범위에 포함하지 않았다.

## 검증과 재현

[개발 환경 준비](METHOD-v11.md) 후 아래 명령을 프로젝트 루트에서 실행한다. 검증에는 Python과 Pillow가 필요하고 새로 촬영하려면 FFmpeg, 원본 셰이더 ZIP 두 개와 기존 게임 개발 환경이 필요하다. 새 시험은 사용하지 않은 접두사를 지정한다. 압축본에는 외부 모드, 셰이더팩, 게임 클라이언트, 서버 월드를 포함하지 않는다.

~~~sh
python3 game/verify_compat.py game/results-v12
javac -d build/compat-tests game/src/vescryl/MaterialRules.java game/tests/MaterialRulesTest.java
java -ea -cp build/compat-tests MaterialRulesTest
cargo test --offline --locked --release
cargo test --offline --locked --release --manifest-path shader/Cargo.toml -- --include-ignored
bash game/compat.sh newtest12 ../cshue-framework/dev/server/run/eula.txt
~~~

이번 비교에서는 먼저 Iris와 V11을 촬영한 뒤 같은 월드에서 서버를 다시 열고 V12를 촬영했다. V12의 전체 화면 셰이더 입력만 증거 파일에 기록했다. 비교군과 V11의 초기 계측에서는 사용되지 않는 엔티티 프로그램의 이전 값이 함께 조회되어 해당 데이터는 비교에서 제외했다. 화면 차이는 별도로 저장한 무손실 PNG를 사용해 다시 계산할 수 있다.
