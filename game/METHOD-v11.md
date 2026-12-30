# V11 대형 클라이언트 모드팩 시험 방법

[실측 보고서](RESULTS-v11.md) · 구성 변경 목록 (`results-v11/pack.csv`) · 공통 모드 버전과 SHA-512 (`results-v11/mods.csv`) · 실행별 로더 및 진단 정보 (`results-v11/clients.csv`)

## 모드팩 구성

Minecraft 26.3용 [Azure Visuals v1.6](https://modrinth.com/modpack/azure-visuals/version/YJBilDPI)을 선택했다. 사용자 지정 팩이 없는 상태에서 이전 실험의 게임 버전을 유지하고 Plasmo Voice가 포함된 그래픽 중심의 대형 클라이언트 팩을 비교하기 위한 선택이다. 서버에는 월드 생성과 기계·자동화 모드를 추가하지 않았다.

- [준비 코드](azure_fetch.py)는 배포본과 파일별 SHA-512를 확인하고 [실행기](azure.py)가 모드와 리소스를 각 클라이언트 폴더에 복사한다. 원본 색인에서 mods/ 항목은 207개, 리소스팩은 21개다. 기존 사용자 프로필은 변경하지 않는다.
- 원본 JAR 176개를 그대로 유지했다. Sodium 0.9.4와 충돌한 More Culling 및 Fusion은 두 구성에서 동일하게 1.9.2와 1.3.20으로 갱신했다. 이 178개 외에 양쪽에서 개발 클래스 경로의 Fabric API 0.170.0을 사용했다. Sodium 0.9.4와 Iris 1.12.3은 비교군에만 추가했다. 이로써 이전 V10 시험과 비교 모드 버전이 같다.
- 원본 중 공통 178개에 포함되지 않는 29개는 별도 경로에서 관리하는 Fabric API와 렌더러 2개, 전용 부가 모드 10개, 녹화 관련 모드 5개, 계정·터널 도구 3개, 프레임 제어 모드 2개, HDR 모드, MossyLib와 이를 필요로 하는 모드 3개, Better Clouds다. Voxy 및 관련 기능은 양쪽 모두 껐다.
- 설정 값 (`results-v11/settings.json`)은 동일하게 유지했다. 팩의 configureddefaults 아래 config를 복사하되 실험의 Iris 설정과 Sodium 기본 설정을 사용한다. 팩에 포함된 리소스팩은 설치하고 기본 활성 목록은 팩의 options에서 가져온다. 최종 활성화 기록에는 일부 자동 선택과 제거가 반영되어 있다. 팩이 제공하는 다른 셰이더는 사용하지 않는다.

## 시간과 날씨

[비행 제어](src/vescryl/Flight.java)는 동일한 로컬 서버에서 12초 예열 후 실제 관전자 플레이어를 20Hz로 조종한다. 서버의 월드 시뮬레이션은 이전과 같이 고정한다. [클라이언트 기후 제어](src/vescryl/Climate.java)로 월드 시계와 강수 값을 두 구성에 똑같이 적용한다. 오버월드 시계는 6,000틱에서 18,000틱까지 진행한다. 비행 틱 기준으로 시계에 12.5배를 곱해 내림한 값을 더한다. 120틱부터 260틱까지 강수량을 0에서 1로 올리고 620틱까지 유지한다. 780틱에 0으로 돌아온 뒤 자정까지 맑게 유지한다. 실제 비행에서 읽은 시계·태양 각도·강수량 (`results-v11/climate.csv.gz`)을 틱마다 저장한다. 일출, 번개와 강수에 따른 서버 블록 변화는 시험 범위에서 제외했다.

프레임별 소요 시간 (`results-v11/frames.csv.gz`)과 틱별 플레이어 이동 (`results-v11/path.csv.gz`)을 대조해 다섯 구간 (`results-v11/bands.csv`)을 구성한다. 각 경계에서는 그 틱에 기록된 완료 프레임 수를 기준으로 나눈다. 구간을 합쳤을 때 실행의 전체 프레임 수와 소요 시간에 일치하는지 검증한다. 1초 그래프는 실제 경과 시간으로 나눠 틱 경계와 약간 다를 수 있다.

## 셰이더 호환 경로

[Java 연결부](src/vescryl/High.java)는 기존 공유 버퍼의 빈 공간에 태양 각도, 비, 젖음, 월드 시각과 하늘 색을 기록한다. 모드에서 같은 경로 이름을 쓰는 경우를 고려해 블록·엔티티 재질 조회에서 네임스페이스를 구분한다. 등록 시점 차이로 블록 상태 ID가 재질 배열을 벗어나는 경우 기본 재질을 사용한다. 이 팩에는 서버 콘텐츠 모드를 포함하지 않았으므로 임의의 모드 블록이 모두 올바른 재질로 표시되는지는 확인하지 않았다.

[Rust 입력](../shader/src/high/inputs.rs)과 [태양·달 방향 계산](../shader/src/high/climate.rs)을 연결했다. Reimagined의 0도와 Unbound의 −40도 기울기에서 각 팩의 위상과 광원 전환을 반영한다. 강수량과 젖음은 틱마다 별도 속도로 보간한다. 안개색은 카메라 하늘색에서 유도한 근사값이다. Iris와의 색상 동등성은 보장하지 않는다. [V10 최적화](METHOD-v10.md) 중 고정 정오의 그림자 재사용과 후방 영역 제거는 비스듬한 빛에서 오류를 낼 수 있어 V11에서는 끈다. 고정·동적 그림자를 모두 매 프레임 갱신한다. 타이머의 그림자 복원 구간은 두 쿼리 사이의 빈 구간이다. GPU 통계 (`results-v11/gpu.csv`)에서 cache_hits, saved, shadow_skipped가 0이고 rebuilds가 전체 프레임 수와 같아야 한다.

V11은 개발 클라이언트와 JNI 공유 라이브러리를 사용하는 실험판이다. Sodium과 Iris는 비교군에서만 로드한다. 실내, 다른 차원, 모든 엔티티 효과와 손, 별도 렌더 경로가 있는 모드, 임의의 셰이더팩의 지원은 이 시험으로 확인하기 어렵다. Plasmo Voice는 로더에서 클라이언트와 부가 모드 초기화만 확인했다. 음성 서버 연결이나 음성 전송 시험은 진행하지 않았다.

## 실행 순서

[기존 개발 환경 준비](METHOD-high.md)와 [V10 설정](METHOD-v10.md)을 사용한다. 시스템의 Python, Pillow, psutil, OpenJDK 25, Rust 도구 모음, OpenGL 4.5, GLFW, NVIDIA 드라이버와 nvidia-smi가 필요하다. 아래 경로는 현재 워크스페이스 기준이다. 팩 파일과 외부 모드, 게임 자산, 월드, 계정 및 실행 로그 원문은 소스 압축본에 포함하지 않는다. 기존 실행과 이름이 겹치지 않도록 새 접두사와 결과 디렉터리를 지정한다.

~~~sh
python3 game/azure_fetch.py
python3 game/high_pack.py
python3 game/high_pack.py --extended
cargo test --locked --offline --release
cargo test --locked --offline --release --manifest-path shader/Cargo.toml -- --include-ignored
LAB_CHECK_IMAGE=1 bash game/fly.sh v11-high comp11 ../cshue-framework/dev/server/run/eula.txt
python3 game/high_report.py comp11 --out game/results-v11
python3 game/verify_flight.py game/results-v11
python3 game/high_chart.py game/results-v11
python3 game/v11_scenes.py comp11
~~~

실행 순서는 V11 → Iris → Iris → V11 → V11 → Iris다. 본 실험에서 비교군 첫 시도가 840틱 기록 후 종료 코드 143으로 중단됐다. 해당 시도의 파일을 따로 옮기고 외부 부하 기록도 집계에서 뺐다. 로컬 서버를 재시작하고 같은 월드와 설정으로 두 번째 순서부터 다섯 번을 이어서 진행했다. 갑자기 중단된 원인은 확인하지 못했다. 완료된 여섯 번은 모든 프레임을 집계했다.

추가로 Complementary Unbound (`results-v11/unbound/pipeline.txt`)를 시험할 때는 해당 원본 ZIP이 필요하다. 아래 한 바퀴는 Reimagined 수치에 포함하지 않는다.

~~~sh
LAB_AZURE=1 LAB_CLIMATE=1 LAB_FLIGHT=1 LAB_LAPS=1 LAB_CHECK_IMAGE=1 LAB_SERIES8=1 LAB_UNBOUND=1 python3 game/run.py --prefix aztry5 --eula ../cshue-framework/dev/server/run/eula.txt v11
PYTHONPATH=game python3 -c 'from pathlib import Path; import v11_report; v11_report.export_extra(Path("game/results-v11"),Path("build/mc/aztry5-1-v11"))'
~~~

[집계 검증기](verify_flight.py)와 [모드팩 및 시계 검증기](v11_report.py)는 원본의 프레임 수와 소요 시간, 1초 구간, 이동 거리, 화면 렌더링 횟수, GC, 패스별 GPU 수치, 모드 목록과 기후 변화 기록을 확인한다. 기존 결과를 재검증하는 데는 Python 표준 라이브러리만 필요하다. 정오와 자정 화면은 프레임 측정 시작 직전과 종료 직후에 읽었다. 원본 픽셀을 PNG로 변환한 화면 비교 파일을 다시 생성할 때는 FFmpeg가 필요하다.
