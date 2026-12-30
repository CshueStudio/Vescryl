# Minecraft 렌더링 실험 방법

## 적용한 부분

[공유 버퍼 구현](src/vescryl/Mask.java)은 Fabric의 [SectionCompiler Mixin](src/vescryl/mixin/CullHook.java)에서 실행된다. Java의 각 청크 작업 스레드가 16×16×16 섹션에 대해 네이티브 바이트 순서의 입력·출력 직접 버퍼를 16 KiB씩 재사용한다. Java가 게임의 읽기 전용 섹션 스냅샷에서 블록 상태를 읽어 고체 여부를 기록하고 상태 참조도 캐시한다. [JNI 함수](../src/lib.rs)는 섹션당 한 번 같은 메모리를 읽고 여섯 방향 노출 마스크를 쓴다. Java의 기존 청크 작업 스레드에서 동기 실행하며 Rust 스레드 풀을 추가로 가동하지 않는다.

결과는 실제 모델 생성 여부를 결정한다. 내부가 전부 막힌 돌·흙 등 10종의 기본 지형 블록만 모델 생성을 건너뛴다. 경계 바깥은 노출로 처리한다. 광원 처리, 유체, 블록 엔티티, 가시성 그래프 및 GPU 제출은 기존 게임 경로를 유지한다. 이 방식은 JNI 경계의 배열 복사를 피한다. Java 객체에서 입력을 준비하는 시간과 결과를 읽는 비용은 여전히 든다. 상태 캐싱과 마스크 적용이 동시에 바뀌어서 Rust 언어만의 효과를 나타내지 않는다.

기본 리소스팩에서 검증했다. 리소스팩이나 다른 모드가 기본 블록 모델을 교체하면 허용 목록도 안전하다고 보장할 수 없다. Sodium은 섹션 빌더를 교체하므로 단독 비교군으로 실행한다. 이 실험 JAR은 테스트 중 창 숨김, 마우스 잠금 방지, 자동 종료를 수행하므로 플레이용 프로필에 설치하지 않는다.

## 측정 환경

- 2026-12-30 KST, Fedora Linux x86-64, Core i5-12400F 6코어 12스레드, RTX 3060 Ti 8 GiB, 드라이버 620.85.02, 시스템 메모리 64 GiB.
- Minecraft Java 26.3 개발용 클라이언트, Fabric Loader 0.20.1, Fabric API 0.170.0+26.3. 비교군은 [Sodium 0.9.4 Fabric](https://modrinth.com/mod/sodium/version/WpLMZKBh) 기본 설정이다. Sodium이 NVIDIA 드라이버 관련 우회 설정을 자동 적용했다.
- OpenJDK 25.0.5.1, G1, 클라이언트 힙 2~4 GiB. JNI 계산 라이브러리는 Rust 1.101.0 release로 빌드했다. 추가 셰이더·모드팩 없이 로컬 테스트 계정으로 실행했다. 외부 계정 정보와 Realms 인증 오류는 로컬 월드 접속이나 렌더링을 막지 않았다.
- SDL X11, XWayland, NVIDIA OpenGL, 1920×1080, VSync 끔, 게임 최대 FPS 설정 260. 이 버전에서 260은 프레임 제한기를 건너뛰는 값이다. 숨긴 창에서 실제 월드 렌더 호출과 프레임 간격을 기록했다. 매 실행 예열 직후 렌더 타깃의 크기와 색 분포를 검사했다. 화면 표시까지 걸리는 지연과 입력 지연은 측정하지 않았다.
- 전용 테스트 서버는 127.0.0.1에만 바인딩했다. 시드 777, 관전자, 좌표 (96, 105, 32), yaw 0°, pitch 27°, 정오, 맑음, 월드 틱 정지, 클라이언트 렌더 거리 10청크, 서버 시야 12청크, 시뮬레이션 거리 5청크다. 네트워크·월드 생성·서버 TPS를 측정하는 실험에는 쓸 수 없다.

## 절차와 지표

각 구성마다 새 JVM과 별도 게임 디렉터리를 썼다. 순서는 기본 → 공유 → Sodium, 공유 → Sodium → 기본, Sodium → 기본 → 공유다. 독립적인 [검증 코드](src/vescryl/Trial.java)가 플레이어 좌표, 월드 화면, 렌더 호출을 확인한다.

1. 접속 및 위치 확인 후 15초간 예열한다.
2. 정지 화면을 10초 측정한다.
3. 12초간 초당 한 번 같은 675개 섹션 좌표 범위에 재빌드를 요청한다. x는 −1~13, y는 2~6, z는 2~10이다. 전체 675개를 매번 강제로 처리한다고 가정하지 않는다. 각 렌더러가 가시성 등에 따라 실제로 선택하는 작업 개수를 기록한다. 새 지형 생성이나 실제 비행과는 부하가 다르다.
4. 매 프레임 종료 시각의 차를 나노초로 수집하고 구간이 끝난 뒤에만 기록한다. 월드 렌더 호출 수와 간격 개수가 다르면 무효로 처리한다. 평균 FPS는 프레임 수를 경과 초로 나눈 값이다. 하위 1% FPS는 가장 느린 1% 프레임 수를 올림하고 그 프레임들의 평균 시간의 역수를 취한다. 대표값은 세 실행에 대한 지표별 중앙값이다. GC 횟수와 소요 시간은 JVM 관리 빈의 차이를 합산한다. GC 시간은 개별 프레임 멈춤 시간과 일치하지 않을 수 있다.
5. 마지막 작업 완료 시간은 각 요청 직전부터 다음 요청 전까지 관찰한 마지막 메시 작업 반환 시각까지다. 12개 값의 중앙값을 구한 뒤 세 실행의 중앙값을 취한다. GPU 업로드나 화면 반영은 포함하지 않는다. 기본과 공유는 SectionCompiler.compile을, Sodium은 ChunkBuilderMeshingTask.execute를 계측한다. 각 함수의 책임과 스케줄링이 달라 단순히 작업 하나의 속도로 읽을 수 없다.
6. 약 1초마다 CPU 전체 사용률에서 해당 Java 클라이언트의 CPU 시간 비중을 빼 다른 프로세스 부하를 추정했다. GPU는 nvidia-smi의 장치 전체 사용률이다. 구간 시작이나 끝에 걸친 표본은 인접 구간을 일부 포함할 수 있다. 이 PC의 다른 작업을 중단하거나 우선순위를 바꾸지 않았다.
7. 별도 진단 실행에서는 10초간 예열하고 2초간 정지한 뒤 같은 12회의 재빌드를 요청한다. 앞 네 번을 제외하고 [ThreadMXBean](src/vescryl/Profile.java)으로 빌더 함수 안에서 사용한 스레드 CPU 시간과 Java 힙 할당 바이트를 집계한다. 스레드 합계는 병렬로 겹치는 시간을 포함한다. 네이티브 버퍼나 GPU 메모리, 작업 외부의 스냅샷 준비·큐 처리·업로드 비용은 여기에 들어가지 않는다. 이 실행의 FPS는 비교표에서 제외한다.

## 다시 실행하기

Linux에서 JDK 25, Python 3, Rust와 Cargo, NVIDIA OpenGL 4.5 이상이 가능한 X11 또는 XWayland, 로컬에 준비된 Minecraft 26.3 Loom 캐시와 승인된 개발 서버 eula.txt를 사용한다. 하위 명령은 모두 vescryl에서 실행한다. 기본 클래스 경로는 옆 프로젝트의 dev/client/build/loom-cache/argFiles/runClient1에서 읽는다. LAB_LOOM_ARGS 환경 변수로 변경할 수 있다. 게임과 에셋은 배포하지 않는다. 서버를 시작하기 전에 기존 테스트 서버가 해당 포트를 사용 중이지 않은지 확인한다.

```sh
mkdir -p build/mc
cargo fetch --locked
curl -fL 'https://cdn.modrinth.com/data/AANobbMI/versions/WpLMZKBh/sodium-fabric-0.9.4%2Bmc26.3.jar' -o build/mc/sodium.jar
EULA=../cshue-framework/dev/server/run/eula.txt
python3 game/run.py --eula "$EULA" --check --prefix verifynew base rust
python3 game/analyze.py --check-mesh build/mc/verifynew-1-base build/mc/verifynew-2-rust
python3 game/run.py --eula "$EULA" --prefix repeat series
python3 game/analyze.py --prefix repeat --out build/mc/repeat-results
python3 game/chart.py build/mc/repeat-results
python3 game/run.py --eula "$EULA" --profile --prefix diag base rust sodium
python3 game/analyze.py --profile --prefix diag --out build/mc/repeat-results
```

CPU·GPU 관찰도 필요하면 psutil을 준비한 뒤 별도 터미널에서 본 측정 직전에 `python3 game/observe.py --prefix repeat > build/mc/repeat-load.csv`를 실행하고 본 분석에 `--load build/mc/repeat-load.csv`를 추가한다. 이미 존재하는 클라이언트 폴더를 덮어쓰지 않으므로 다시 실행할 때는 새 접두사를 쓴다. Sodium JAR의 SHA-512는 [실행기](run.py)에서 확인한다. 처음 쓴 임시 서버의 콘솔 FIFO는 재현 스크립트에서 표준 입력 파이프로 바꿨다.
