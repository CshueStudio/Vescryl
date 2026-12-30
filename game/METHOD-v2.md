# 공유 버퍼 2차 실험 절차

## 구현

[1차 실험](README.md)의 Java 25 클라이언트와 JNI 계산 라이브러리를 사용했다. Java가 직접 버퍼를 소유한다. Rust는 동기 호출 안에서 버퍼의 용량과 쓰기 범위를 검사하며 호출이 끝나면 포인터를 보관하지 않는다.

### 변경된 칸과 그 이웃

- [ChangeHook](src/vescryl/mixin/ChangeHook.java)이 LevelChunkSection의 표준 블록 쓰기와 전체 패킷 수신을 추적한다. 불투명 여부가 달라질 때만 섹션의 공유 메모리 1바이트와 재계산 목록을 갱신한다. 모델 자체는 항상 현재 SectionCopy에서 읽는다.
- [Delta](src/vescryl/Delta.java)는 메시를 만든 섹션당 최대 5 KiB의 직접 버퍼를 사용한다. 4,096바이트는 고체 여부, 512바이트는 내부 블록 비트맵, 나머지는 16비트 위치 256개다. 최초 실행이나 새 패킷 수신 후에는 전체 입력을 구성한다. 변경 목록 한도를 초과하면 이미 갱신한 입력에서 비트맵 전체를 다시 계산한다.
- [Rust](../src/game.rs)는 위치별로 중심과 여섯 이웃의 상태를 다시 계산한다. 경계 블록은 숨기지 않는다. 대기 중인 스냅샷과 현재 캐시의 버전이 다르면 [작업 전용 메모리](src/vescryl/CachedMask.java)로 계산하고 최신 캐시는 유지한다. 계산 후에는 잠금을 풀기 전에 512바이트 비트맵을 작업 스레드로 복사한다.

### 정점 생성과 버퍼

- Fabric API의 Indigo 9.1.31이 모델·조명·UV를 정한 뒤 [IndigoHook](src/vescryl/mixin/IndigoHook.java)이 불투명·컷아웃 레이어의 면 데이터를 수집한다. 초기 검증에서 기본 게임의 모델 출력 함수만 가로채면 Indigo에서 Rust 정점 생성 호출 수가 0임을 확인했다. 해당 실행은 결과에서 제외했다.
- [VertexBatch](src/vescryl/VertexBatch.java)는 작업 스레드마다 64 KiB짜리 버퍼 2개를 재사용한다. 한 번에 최대 512개 면을 넘긴다. Rust가 같은 메모리 안에서 32바이트의 Indigo 정점 데이터를 28바이트 BLOCK 정점으로 압축하고 색상 채널 순서를 바꾸며 출력 위치를 관리한다. [WriterHook](src/vescryl/mixin/WriterHook.java)이 게임의 ByteBufferBuilder에서 필요한 바이트를 한 번에 예약하고 복사한다.
- Indigo 입력 배열에서 직접 버퍼로, 출력에서 게임 버퍼로 복사가 남는다. 유체는 기존 코드가 처리하고 같은 버퍼에 쓰기 직전에 대기 중인 면을 먼저 내보낸다. 반투명 레이어, 최종 인덱스 정렬, 월드 조명, GPU 버퍼 수명과 제출도 기존 게임이 담당한다.

### 렌더 스레드 할당

기존판 JFR (`results-v2/v1-allocation-samples.txt`)에서 RenderSectionBufferSlice가 렌더 스레드 할당 가중 표본의 74.1%였다. 별도 실행의 표본 비율이므로 절감률은 아래 ThreadMXBean으로 측정했다.

- [개선판](src/vescryl/mixin/SliceHook.java)은 버퍼 두 개의 객체 동일성과 두 오프셋이 모두 같을 때만 불변 기록을 재사용한다. 캐시는 디스패처당 16,384칸이다. 현재 GPU 할당 조회는 매번 수행한다. 읽기 전용 레이어 목록은 첫 사용 시에만 만든다.
- [개선판+](src/vescryl/mixin/DrawHook.java)는 간접 그리기 경로에서 섹션 정보와 인덱스 그리기 명령의 모든 필드를 확인하고 일치하는 불변 기록을 재사용한다. 최대 4,096개 섹션 정보와 8,192개 명령을 보관한다. CPU에서 GPU 데이터로 변환할 때만 쓰는 임시 목록도 재사용한다. 반환되는 렌더 목록이나 GPU 메모리는 공유하지 않는다. 한도를 벗어나는 요청은 새 기록을 만든다.

## 실험 설계

하드웨어와 기본 설정은 [기존 절차](METHOD.md)를 따랐다. Core i5-12400F, RTX 3060 Ti 8 GiB, NVIDIA 620.85.02, Java 25.0.5.1, G1, Minecraft 26.3, Fabric Loader 0.20.1, Fabric API 0.170.0+26.3, Sodium 0.9.4 기본 설정이다. 1920×1080, OpenGL, VSync 끔, FPS 제한 해제, 렌더 거리 10청크다. 숨긴 X11 창에서 월드 렌더링 횟수와 프레임 간격 수를 비교하고, 예열 후 실제 렌더 타깃을 읽어 색 분포를 확인했다.

- 시드 777, 좌표 (96, 105, 32), yaw 0°, pitch 27°, 관전자 시점, 정오, 맑음, 월드 틱 정지. 접속 후 15초를 예열하고 4·6·8·10초에 동일 범위를 재빌드한다.
- 고정 화면 10초 후 12초 동안 매초 클라이언트의 섹션 (6, 4, 5)에서 같은 64개 지형 블록을 공기로 바꾸고 다음 요청 때 원상 복구한다. 각 실행에서 좌표 목록의 서명을 대조한다. [Edits](src/vescryl/Edits.java)는 테스트 클라이언트의 LevelChunkSection만 수정한다. 일반 게임의 블록 설치, 서버 전송, 조명 갱신 비용은 재현하지 않는다.
- 매 요청에 x −1~13, y 2~6, z 2~10의 675개 섹션 좌표를 dirty로 표시한다. 가시성 판단과 작업 스케줄링은 각 렌더러의 기본값이며 실제 메시 작업량은 다르다.
- 기존판 → 개선판 → Sodium, 개선판 → Sodium → 기존판, Sodium → 기존판 → 개선판 순서로 9회 실행했다. 그 후 개선판+를 별도 실행 3회로 추가했다. 각 실행은 새 JVM이다. 1차 실험의 FPS는 이번 표에 섞지 않았다.
- 이번에는 모든 실행에서 작업 스레드와 메인 스레드의 ThreadMXBean 계측을 켰다. CPU·힙은 각 실행에서 마지막 8개 요청을 사용한다. CPU 합계는 동시에 일한 스레드의 시간을 모두 더하므로 경과 시간보다 클 수 있다. 빌더 힙은 호출 범위 안의 Java 힙 할당량이다. 직접 버퍼·GPU 메모리·준비 단계는 포함하지 않는다. 메인 힙은 해당 스레드 할당 바이트를 프레임 수로 나눈 값이다.
- 평균 FPS는 전체 프레임 수를 구간 길이로 나눈다. 하위 1%는 가장 느린 1% 프레임의 평균 소요 시간을 FPS로 환산한다. 요청 직후 최장 프레임은 각 요청 후 100ms 안에 시작된 프레임 중 최장 시간이다. 마지막 작업 반환은 같은 요청에서 관측한 마지막 빌더 반환까지 걸린 시간이다. 두 지연 지표 모두 매 실행 12개 값의 중앙값을 쓴다. 각 구성의 대표값은 실행별 지표 3개의 중앙값이다. GC 시간은 JVM이 보고한 누적 수집 시간의 구간별 차이다.
- 실험 중 여타 작업의 CPU 사용률은 전체 CPU 사용률에서 클라이언트 프로세스의 비중을 뺀 근삿값이다. GPU 사용률은 장치 전체의 값이다. 1초 간격 표본은 구간 경계 시점을 일부 걸칠 수 있다.

## 재현

[기존 준비 절차](METHOD.md)에 따라 Loom 개발 캐시와 해당 Sodium JAR을 준비한다. 이 폴더의 상위 디렉터리에서 실행한다. CPU·GPU 관찰 도구는 psutil과 nvidia-smi를 사용한다. 저장 폴더가 이미 존재하면 새로운 접두사를 사용한다.

```sh
EULA=../cshue-framework/dev/server/run/eula.txt
cargo test --locked --offline
LAB_EDITS=1 python3 game/run.py --eula "$EULA" --check --prefix integrity base v2
python3 game/analyze.py --check-mesh build/mc/integrity-1-base build/mc/integrity-2-v2

python3 game/observe.py --prefix sweep > build/mc/sweep.csv &
python3 game/run.py --eula "$EULA" --prefix sweep compare
wait
python3 game/observe.py --prefix followup --runs 3 > build/mc/followup.csv &
LAB_EDITS=1 python3 game/run.py --eula "$EULA" --profile --prefix followup v3 v3 v3
wait
tail -n +2 build/mc/followup.csv >> build/mc/sweep.csv
python3 game/analyze.py --compare --prefix sweep --extra-prefix followup --load build/mc/sweep.csv --out build/mc/report
python3 game/chart.py build/mc/report
```

실험용 JAR은 테스트를 위해 창을 숨기고 정해진 좌표에서 블록을 변경한 후 게임을 종료한다. 플레이용 프로필에 설치하지 않는다. 클라이언트와 서버, 에셋, Sodium 파일은 소스 압축본에 포함하지 않는다.
