# 실제 비행 벤치마크 재현과 구현

[결과 보고서](RESULTS-flight.md) · [직전 정지 카메라 실험](RESULTS-v4.md) · [공유 버퍼의 기존 동작](METHOD-v2.md)

## 네 가지 변경

### 1. 동적 작업 예산

[Budget.java](src/vescryl/Budget.java)는 프레임 간격의 이동 평균과 8프레임마다 한 쌍씩 수집한 OpenGL 타임스탬프를 사용한다. 측정이 끝난 질의만 읽고, 대기 중인 질의가 8쌍이면 새 표본을 건너뛴다. GPU 시간은 GameRenderer.render 앞뒤의 명령 시각 차이다. 해당 구간의 유휴 시간도 들어갈 수 있다. CPU와 GPU 표본을 함께 보기 위해 모든 구성에서 동일하게 계측한다.

- 최근 프레임이 길어진 만큼 다음 프레임에서 처리할 수 있는 섹션을 1~6개 범위에서 늘린다. GPU 구간이 프레임 평균의 84% 이상이면 한 단계 낮춘다. 직전 프레임이 3ms와 이동 평균의 두 배를 모두 넘겼다면 4프레임 동안 1개로 줄인다.
- [PriorityHook](src/vescryl/mixin/PriorityHook.java)은 기존의 거리·시선·이동 방향 정렬을 유지하면서 이 상한을 적용한다. [Pipeline](src/vescryl/Pipeline.java)은 지형을 제출할 때 한 번에 최대 4~10개, 합계 0.5~2MiB를 기준으로 삼는다. 단일 메시가 상한보다 크면 하나를 허용해 진행을 보장하고 예외 횟수를 센다. 투명도 정렬과 텍스처 업로드는 이 한도의 대상이 아니다.
- Sodium과 Iris 조합에 연결할 때는 [CompatBudgetHook](src/vescryl/mixin/CompatBudgetHook.java)이 일반 갱신 작업의 업로드 바이트 예산과 위 계산값 중 더 작은 쪽을 사용한다. 즉시 갱신 경로와 Sodium의 자체 작업 선택 순서는 유지한다. 계측 필드 compat_calls는 이 지점을 거친 횟수다. 실제 예산 감소 횟수를 뜻하지 않는다.

### 2. Rust 메모리 풀

[pool.rs](../src/pool.rs)는 크기를 2의 거듭제곱으로 올리고 64바이트 경계에 맞춘 저장 공간을 관리한다. 사용 중인 주소와 반환된 주소를 구분한다. 256바이트부터 8MiB까지의 유휴 블록을 합계 64MiB까지만 유지하며 한도를 넘으면 해제한다. 유휴 메모리 한도와 사용 중인 메모리는 별개다. Java 쪽 [RustPool](src/vescryl/RustPool.java)은 독립 렌더러에서 직접 버퍼 뷰도 재사용한다. 작업 스레드가 읽기 가능한 영역을 원본에서 복사한 뒤 렌더 스레드가 게임의 지형 스테이징 버퍼에 옮길 때까지 슬롯이 대여를 소유한다. 취소·폐기 경로에서도 슬롯이 소유권을 반환한다.

[CompatPoolHook](src/vescryl/mixin/CompatPoolHook.java)은 명시적인 Iris 연동판에서 Sodium NativeBuffer의 원시 할당과 해제를 한 쌍으로 교체한다. Sodium의 참조 추적과 Iris 전용 정점 형식은 유지한다. GC로 모든 메모리를 관리하는 구조가 아니므로 원시 주소를 임의로 공유하거나 대여가 끝난 뷰를 다시 쓰면 안 된다. 이 코드는 Java 클라이언트에서 기존 JNI 라이브러리를 확장하는 버전 전용 실험이다. 메인 스레드 Java 힙 할당에는 Rust, GPU, 직접 버퍼 본체가 포함되지 않는다.

### 3. 셰이더 호환 계층

[FinalPack](src/vescryl/FinalPack.java)은 ZIP 안의 shaders/final.vsh와 final.fsh를 읽고 상대 경로 및 셰이더 루트 기준 include를 확장한다. 기존 호환 프로파일의 일부 정점·색상 표현을 전체 화면 삼각형과 현재 OpenGL 출력으로 변환한다. [Forest](src/vescryl/Forest.java)는 colortex0에 씬 색상 텍스처를 전달하고 출력 뒤 렌더 상태를 복원한다. 이번에 읽은 파일은 직전 실험에서 Iris로도 실행했던 Forest.zip (`results-v4/Forest.zip`)이다. 복사한 ZIP의 바이트가 원본과 같은지 검사하고, 예열이 끝날 때 입력과 출력의 RGB 표본을 비교하며, 실측 중 매 프레임 패스가 호출되는지 확인한다.

독립 로더의 지원 범위는 colortex0 하나만 사용하는 단순한 final 단계와 구현된 GLSL 문법이다. 그림자·다중 패스·추가 유니폼 등은 지원 범위 밖이다. 두 번째 연동 방식은 실제 Iris와 Sodium을 백엔드로 두고 새 메모리 풀과 동적 업로드 예산을 연결한다. [Complementary Reimagined r5.10.1](https://modrinth.com/shader/complementary-reimagined/version/fokAwHpM)은 이 방식으로 HIGH 기본값에서 테스트한다. 독립판의 Indigo 기반 지형 컴파일과 Rust 정점 변환은 이때 비활성이다. [Iris 1.12.3](https://modrinth.com/mod/iris/version/fvZhQOqk) API와 로그에서 팩 활성 상태를 비행 전후에 확인한다.

### 4. 실제 관전자 비행

[Flight](src/vescryl/Flight.java)와 [PilotHook](src/vescryl/mixin/PilotHook.java)이 플레이어의 이동과 회전을 매 클라이언트 틱에 갱신한다. 루프백 서버의 시작 위치 배치에만 tp를 사용한다. 관전자는 LocalPlayer.move를 거치고 일반 위치 패킷 전송, 카메라 보간, 청크 수신, 가시성 처리와 메시 재빌드가 실행된다. [StreamHook](src/vescryl/mixin/StreamHook.java)은 클라이언트가 받은 청크 패킷과 제거 요청을 기록한다. 같은 좌표를 다시 받는 경우도 포함한다.

- 시드 777인 전용 실험 월드, 정오, 맑음, 월드 틱 고정, 관전자. 서버 시야 거리는 12청크, 클라이언트는 10청크다. 1920×1080, OpenGL, VSync 끔, G1, 힙 2~4GiB다. 표시하지 않은 SDL 창에서 실제 월드를 그린다. 로컬 서버와 클라이언트 외의 프로그램은 변경하지 않는다.
- 먼저 한 바퀴를 날아 주변 지형을 준비한다. 새 지형 생성 속도를 겨루는 실험과 다르다. 12초 예열 뒤 시작점 (96, 122, 32)에서 한 바퀴 480틱인 경로를 두 번 돈다. 수평 반경 96블록, 고도 113~131, 아래를 보는 각도 20~34도, 누적 이동 거리 1,216.896블록, 평균 속도 약 25.35블록/초다. 첫 바퀴 뒤 카메라나 메모리를 초기화하지 않는다. 강제 지형 편집은 없다.
- 키보드를 사용하지 않아 첫 예비 측정에서 게임 내 60초 자리 비움 제한이 작동했다. 해당 시리즈는 중단하고 전부 제외했다. 본 측정은 모든 클라이언트에서 inactivityFpsLimit을 minimized로 설정했다. 프레임마다 제한값을 확인해 260 미만이면 측정을 중단한다. 26.3의 설정값 260은 무제한에 해당한다.
- 프레임 종료 간격을 나노초로 수집한다. 시간 합계, 월드 렌더 횟수와 프레임 수 일치, 960번의 이동 좌표, 카메라 이동 거리, 청크 패킷 수, 활성 모드와 경로별 카운터를 [검증](flight_report.py)한다. 마지막 틱 직후에 프레임 측정을 끝내며 남은 작업을 비행 프레임에 더하지 않는다. 초별 FPS는 그 초의 경계를 넘긴 프레임까지 한 묶음으로 계산한다.
- 하위 1%와 0.1%는 매 실행의 전체 간격을 긴 순서대로 정렬하고 각각 개수의 1%, 0.1%를 올림해 그만큼 선택한 뒤 10억을 선택된 간격의 평균으로 나눈 값이다. 대표값은 각 실행에서 구한 지표의 중앙값이다. 첫 바퀴, 긴 프레임과 GC 구간까지 모두 포함한다. 하위 0.1%는 표본 수가 적고 특히 긴 한 프레임의 영향을 크게 받는다.
- 호스트 전체 GPU 사용률과 클라이언트 이외의 CPU 점유율 추정치를 1초 간격으로 기록한다. 같은 PC의 서버와 다른 앱의 부하를 포함한다. 메인 스레드 할당량은 JVM ThreadMXBean 값이다. GC 시간은 JVM 관리 빈에 기록된 수집 시간으로 개별 프레임 정지 시간과 같지 않다.

## 재현하기

[JDK 25와 기존 Loom 환경](METHOD-v4.md)의 설정을 사용한다. 개발용 Minecraft 클라이언트, 서버, 에셋과 Fabric 캐시가 이미 준비된 Linux 환경에서 실행한다. `LAB_LOOM_ARGS`로 기존 클래스 경로 파일을 지정할 수 있다. 게임 JAR와 월드는 배포하지 않는다. 클라이언트는 테스트 전용 창을 숨기고 자동 이동한 뒤 종료한다. 실사용 게임 프로필에 설치할 배포용 모드로 만들지 않았다.

테스트 PC는 i5-12400F, 64GiB RAM, RTX 3060 Ti 8GiB, 드라이버 620.85.02, Fedora, OpenJDK 25.0.5.1, Rust 1.101.0, Minecraft 26.3, Fabric Loader 0.20.1과 Fabric API 0.170.0+26.3이다. 루프백 서버 주소는 127.0.0.1이며 25678 포트를 사용한다. EULA가 수락되어 있는 개발용 서버 파일 경로를 실행기에 지정한다. Python의 psutil과 nvidia-smi가 있어야 부하 표본을 수집한다. 다음 명령은 실험 프로젝트 루트에서 실행한다. 각 시리즈의 접두어는 이전에 쓰지 않은 이름으로 지정한다.

```sh
mkdir -p build/mc
cargo fetch --locked
cargo test --release --offline --locked
curl -fL 'https://cdn.modrinth.com/data/AANobbMI/versions/WpLMZKBh/sodium-fabric-0.9.4%2Bmc26.3.jar' -o build/mc/sodium.jar
curl -fL 'https://cdn.modrinth.com/data/YL57xq9U/versions/fvZhQOqk/iris-fabric-1.12.3%2Bmc26.3.jar' -o build/mc/iris-fvZhQOqk.jar
curl -fL 'https://cdn.modrinth.com/data/HVnmMxH1/versions/fokAwHpM/ComplementaryReimagined_r5.10.1.zip' -o build/mc/ComplementaryReimagined_r5.10.1.zip
javac -proc:none -d build/mc/packcheck game/src/vescryl/FinalPack.java game/tools/PackValidation.java
java -cp build/mc/packcheck vescryl.PackValidation game/results-v4/Forest.zip
EULA=../cshue-framework/dev/server/run/eula.txt
LAB_FLIGHT=1 LAB_LAPS=1 python3 game/run.py --prefix warm --eula "$EULA" sodium
bash game/fly.sh plain routeA "$EULA"
bash game/fly.sh post routeB "$EULA"
bash game/fly.sh high routeC "$EULA"
python3 game/flight_report.py routeA routeB routeC --out build/mc/replay
bash game/flight_extra.sh routeD independent "$EULA"
bash game/flight_extra.sh routeE iris "$EULA"
python3 game/flight_report.py routeD routeE --partial --out build/mc/replay/extra
python3 game/flight_chart.py build/mc/replay
python3 game/verify_flight.py build/mc/replay
```

각 구성은 새 게임 디렉터리와 JVM에서 세 차례 실행한다. 기본 비교는 개선판 → Sodium → Sodium → 개선판 → 개선판 → Sodium 순서다. Forest 비교는 반대로 시작한다. HIGH 비교는 연동판부터 시작한다. 동시 실행은 하지 않는다. 추가 비교는 독립판 → Sodium → Sodium과 Forest → 독립판과 Forest 순서로 각 1회 실행하고, 이후 기본 Iris → 연동판을 각 1회 실행한다. 추가 측정 6회는 본 18회의 통계와 분리했다. 실험 당시의 외부 CPU 부하는 인위적으로 재현하지 않았다.

배포된 원본만 확인하려면 프로젝트 루트에서 `python3 game/verify_flight.py`를 실행한다. 표준 라이브러리로 모든 프레임, 경로의 모든 틱, 하위 두 지표와 구성별 중앙값을 다시 검사한다. 프레임 원본 (`results-flight/frames.csv.gz`)에서 ns는 해당 프레임 간격이다. 이동 경로 (`results-flight/path.csv.gz`)에서 ns는 측정 시작부터 해당 틱까지의 경과 시간이다. frames와 compiled는 그 시점까지의 누적 개수다. 마지막 위치가 갱신된 틱의 렌더링이 뒤따르므로 마지막 경로 표본과 최종 프레임 합계는 다를 수 있다.
