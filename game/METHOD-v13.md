# V13 멀티로더와 콘텐츠 모드 비행 시험

[실측 결과](RESULTS-v13.md) · [로더별 의존성](resources/content13.json) · [서버와 클라이언트 구성](series13.py) · [로더 연결부](multiloader.py)

## 비교 범위

Minecraft 26.3의 Fabric, NeoForge, Forge에 맞춰 별도 클라이언트 JAR을 구성한다. 렌더러 본체는 기존 Java와 Rust 공유 버퍼를 사용한다. 실행별로 새 폴더를 생성하며 테스트 서버는 로컬 주소 127.0.0.1의 허용 목록에 있는 LabTest만 받는다. 원래 벤치마크 월드는 각 로더의 격리 폴더로 복사한다.

- **Fabric**은 [Azure Visuals v1.6](https://modrinth.com/modpack/azure-visuals/version/YJBilDPI)의 [V12 호환 구성](RESULTS-v12.md) 184개에 양쪽 서버와 클라이언트가 공유하는 콘텐츠 모드 JAR 9개를 더한다. Fabric API는 개발 클래스 경로에 있으며 193개에 포함하지 않는다. 원본 모드팩의 제외 및 교체 내역은 목록 (`results-v13/pack.csv`)에 남긴다.
- **공통 콘텐츠**는 Macaw’s Furniture, Bridges, Roofs, Lights and Lamps, Doors다. 각 로더에 맞는 파일을 사용한다. Fabric에는 [Create Fly](https://modrinth.com/mod/create-fly), Tech Reborn, Farmer’s Delight Refabricated, Friends & Foes도 포함한다. Create Fly는 커뮤니티 포트다. Tech Reborn에 포함된 RebornCore는 중복으로 설치하지 않는다.
- **NeoForge와 Forge**는 각각 별도의 FML 클라이언트와 전용 서버를 사용한다. 다섯 Macaw’s 모드를 양쪽에 설치한다. 두 로더에는 Fabric 전용 Indigo와 정점 일괄 처리 훅을 넣지 않는다. 기본 BlockModelLighter에서 주변광 차폐 값을 추출하고, 로더의 지형 선택과 업로드 처리를 유지한다. NeoForge의 추가 지형 목록을 비동기 컴파일에도 전달한다. 반복 측정 통계는 Fabric으로 한정한다.

## 비행과 판정

- 시드 777인 오버월드, 시뮬레이션 고정, 렌더 거리 10청크, 시뮬레이션 거리 5청크, 1920×1080, OpenGL, 수직 동기화 끔, FPS 제한 260, Java 25 ZGC를 적용한다. 비행 중 서버의 기계가 생산하는 아이템이나 공장 부하는 측정하지 않는다.
- 서버 명령으로 경로 위 여덟 지점에 플랫폼을 만든다. Fabric은 각 지점에 13종을 두 세트씩 총 208개 배치한다. 다른 두 로더에서는 5종씩 총 80개다. 두 칸짜리 문은 아래 칸만 센다. [클라이언트 검사](src/vescryl/ContentCheck.java)는 월드에서 받은 블록 ID를 대조하고 블록 엔티티가 필요한 상태에는 실제 객체가 있는지도 확인한다. 첫 지점은 출발 전, 나머지는 첫 바퀴에서 60틱마다 확인한다. 전체 블록의 시각적 일치나 기계 동작을 보증하는 검사는 아니다.
- 관전자 플레이어가 960틱 동안 1,216.896블록을 이동한다. 비행 도중 화면을 저장하거나 경로를 멈추지 않는다. 동일한 틱 기준으로 정오부터 자정까지 시간과 강수량을 바꾼다. 첫 화면은 비행 전, 마지막 화면은 타이머를 멈춘 직후 읽는다. 화면마다 GL 픽셀 전송 상태를 저장하고 복원한다.
- Fabric 실행 순서는 V13, Iris, Iris, V13, V13, Iris다. V13은 독립 셰이더 경로를 사용하며 비교군에서는 Sodium 0.9.4와 Iris 1.12.3을 사용한다. 양쪽에 동일한 Complementary Reimagined r5.10.1 HIGH ZIP의 SHA-512를 검사한다. V13은 지원하는 셰이더 프로그램 15개의 연결을 확인한다. Iris는 시작과 종료 때 팩 이름과 활성 여부를 확인한다.
- 평균 FPS는 총 프레임 수를 전체 측정 초로 나눈다. 하위 1%와 0.1% FPS는 프레임 시간이 긴 순서로 해당 비율만큼 올림해 뽑고 그 평균 소요 시간의 역수를 쓴다. 실행 순서를 유지한 채 부하 차이를 점검하려고 V13과 Iris를 한 번씩 더 실행했다. 대표 수치는 각 지표의 네 번 중앙값으로, 정렬 후 가운데 두 값의 평균이다. 합산값은 모든 프레임을 모아 별도 계산한다. 하위 0.1%는 매번 몇 프레임으로 결정되므로 반복별 범위도 확인한다.

## 재현

[기본 환경](METHOD-high.md)과 [V11 개발 환경](METHOD-v11.md)이 필요하다. 기존 Fabric Loom 실행 인수 파일과 시험용 월드, 이미 허용한 로컬 서버의 EULA 파일, 해당 셰이더 ZIP을 사용한다. 최초 FML 시험은 별도 설치 폴더에 로더와 공개 의존성을 내려받는다. Linux x86-64에서 실행한다. 아래 명령의 접두사는 새 폴더 이름이므로 다시 측정할 때 바꾼다.

~~~sh
eula=../cshue-framework/dev/server/run/eula.txt
python3 game/azure_fetch.py --compat
bash game/fly13.sh comp13 "$eula"
bash game/fly13.sh paired13 "$eula" pair
python3 game/high_report.py comp13 --repeat-pair paired13 --out game/results-v13
python3 game/high_chart.py game/results-v13
python3 game/v11_scenes.py comp13 v13
python3 game/verify_flight.py game/results-v13
python3 game/series13.py neoforge neo13d v13 iris --eula "$eula"
python3 game/series13.py forge forge13b v13 --eula "$eula"
python3 game/loader_report.py game/results-v13/loaders neoforge=neo13d-1-v13 neoforge=neo13d-2-iris forge=forge13b-1-v13
~~~

저장된 결과만 다시 검산할 때는 다음 명령을 쓴다.

~~~sh
python3 game/verify_flight.py game/results-v13
python3 game/loader_report.py game/results-v13/loaders
~~~

## 시험 중단과 부하 기록

처음 시작한 비교군 클라이언트가 600틱을 기록하고 종료 코드 143으로 중단됐다. 원인은 확인되지 않았다. 중단된 실행과 외부 부하 표본을 따로 보관했다. 서버를 다시 시작하고 기존 두 번째 순서부터 이어 측정했다. 여섯 번을 통계에 모두 유지하고, 부하 차이가 확인된 첫 번째 쌍과 같은 순서로 두 번을 더 측정했다. 외부 부하 원본 (`results-v13/load.csv`)은 측정 중 약 1초 간격의 표본이다. 게임 외 CPU는 시스템 전체에서 게임 클라이언트의 CPU 사용량을 뺀 추정치이며, 로컬 전용 서버의 사용량이 포함된다. 프레임 내부의 CPU와 GPU 시간은 따로 분해하지 않았다.

## 호환성 수정과 한계

- [캡처 대기열](src/vescryl/Readbacks.java)은 HDR Mod 3.2.7이 한 번에 하나만 관리하는 임시 텍스처를 중복 해제하지 않도록 비동기 캡처를 순차 처리한다. 실제 HDR 출력은 검증하지 않았다. 프로필은 SDR이다.
- [툴팁 훅](src/vescryl/mixin/PonderTooltipHook.java)은 Create Fly의 키 안내가 백그라운드 검색 색인 생성 중 폰트 텍스처를 업로드하지 않도록 한다. 화면에 표시하는 툴팁은 유지한다. 이 키 안내 문구는 검색 색인에서 제외될 수 있다.
- [화면 검사](src/vescryl/Trial.java)는 호출 직전의 픽셀 전송 설정을 복원한다. 모드가 남긴 224픽셀 행 간격으로 1,920픽셀에 해당하는 화면을 읽으면 행이 겹친다. 사전 시험에서 확인한 이 문제와 어두운 장면의 색상 판정 오류를 고쳤다. 중단한 시험과 진단용 실행은 성능 통계에 넣지 않았다.
- [커스텀 지형 처리](src/vescryl/mixin/NeoCompileHook.java)는 NeoForge의 추가 모델 목록을 받는 메서드에만 적용한다. [Forge 빌드](multiloader.py)는 Mixin의 Redirect 주석 형식 차이로 해당 훅을 별도 컴파일한다.
- 월드의 모든 모드 기능, 임의의 셰이더, 멀티플레이 음성 전송, 실제 공장의 가동 상태, 네더와 엔드는 이 시험 범위 밖이다. 개발용 실행기에 연결한 프로토타입이며 기존 Rust 공유 라이브러리가 필요하다.
