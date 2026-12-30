# 네 가지 변경과 셰이더 실험 재현하기

[측정 결과](RESULTS-v4.md) · [이전판의 공유 버퍼와 Rust 처리 범위](METHOD-v2.md) · [기본 환경](METHOD.md)

## 이번에 달라진 부분

Minecraft 26.3 Fabric에서 실험하는 클라이언트 모드다. `v3`는 직전 실험의 개선판+이고 `v4`가 이번 개선판이다. 두 버전 모두 기존 Java 클라이언트와 JNI 공유 버퍼, Rust의 마스크 갱신과 정점 패킹, Indigo 및 렌더 명령 캐시를 사용한다. 이번 변경은 대부분 Java에서 처리하는 렌더링 작업의 순서와 스레드 간 전달에 집중했다. 실험용 모드에는 벤치마크가 끝나면 게임을 종료하는 동작이 들어 있다.

1. **동기화 대기 계측**. [DispatchHook](src/vescryl/mixin/DispatchHook.java)은 지형 버퍼를 다루는 렌더 스레드의 잠금 획득 시간과 최댓값을 측정한다. [DestinationHook](src/vescryl/mixin/DestinationHook.java)은 레이어 버퍼를 등록할 때 작업 스레드와 렌더 스레드의 잠금 획득 시간을 구분한다. 이전판에도 비교용으로 같은 지점의 계측을 적용했다. 시간에는 호출 비용과 스레드가 스케줄되지 않은 시간도 들어간다. 이 수치로 모든 동기화나 GPU 대기를 설명할 수는 없다.
2. **업로드 상한**. [Pipeline](src/vescryl/Pipeline.java)은 한 번의 지형 업로드에 새로 넣는 메시를 6개, 정점과 인덱스 합계 1 MiB로 제한한다. 한 메시만으로 상한을 넘으면 대기열이 막히지 않도록 그 메시 하나를 허용하고 횟수를 기록한다. 실험 검증기는 이 예외가 발생하면 실패한다. 별도 투명도 재정렬과 텍스처 전송은 이 예산 밖이다.
3. **비동기 메시 제출과 여러 버퍼**. [AsyncHook](src/vescryl/mixin/AsyncHook.java)은 가까운 섹션의 동기 컴파일도 게임의 비동기 작업 풀로 보낸다. [PublishHook](src/vescryl/mixin/PublishHook.java)은 원래 버퍼가 닫히기 전에 레이어별 데이터를 독립된 직접 버퍼로 복사하고 전체 메시가 준비된 후에 제출한다. CPU 쪽 버퍼를 여러 개 순환하며, 반환된 빈 슬롯은 최대 64개만 보관한다. 준비된 메시가 24개 이상이면 새 요청의 선정을 잠시 멈춘다. 이미 시작한 작업은 끝까지 진행한다. 섹션이 재사용되거나 갱신될 때 이전 작업 토큰은 무효가 된다. GPU 명령과 게임의 업로드 콜백은 렌더 스레드에 남는다. 이 과정에는 추가 메모리 복사가 든다.
4. **거리·시선·이동 방향 우선순위**. [PriorityHook](src/vescryl/mixin/PriorityHook.java)은 시선 앞 8블록을 기준으로 거리를 계산한다. 최근 120ms 안에 이동했다면 그 방향으로 최대 한 섹션을 더 앞서 본다. 32블록 이상의 순간이동은 예측에 쓰지 않는다. 플레이어가 바꾼 섹션에 높은 우선순위를 부여한다. 매 프레임 최대 두 섹션을 뽑은 뒤 주변 스냅샷을 만들며, 이번에 선택되지 않은 섹션은 갱신 표시를 유지한다. 대량 변경이 계속 들어올 때 멀리 있는 작업의 지연 상한은 보장하지 않는다.

선정 상한은 별도 예비 실행에서 정했다. 5개씩 허용했을 때 검증용 4초 구간에서 느린 프레임이 다수 남아 2개로 낮췄다. 두 예비 실행의 구간 길이와 검사 부하가 달라 각각의 수치를 성능 비교에 쓰지 않았다.

## 비교 조건

- [실행기](run.py)는 기존 개발용 클래스 경로를 읽고 각 클라이언트에 별도 디렉터리를 만든다. [서버](world.py)는 기존에 EULA가 수락된 환경에서 로컬 루프백으로만 연다. 게임 창을 숨긴 실제 OpenGL 렌더링이며 월드 프레임 수, 해상도, 화면 색상 표본을 확인한다.
- 시드 777, 정오, 맑음, 틱 고정, 관전자 좌표 (96, 105, 32), 회전 (0°, 27°), 1920×1080, 렌더 거리 10청크, VSync 끔, G1 힙 2~4 GiB. 예열 15초에 지형 재빌드 4회, 정지 10초, 블록 변경 12초 순서다. 시작과 종료, 화면 색상 검사, 결과 파일 저장은 FPS 구간에서 제외했다.
- [블록 변경](src/vescryl/Edits.java)은 매초 클라이언트의 같은 돌 블록 64개를 제거하거나 복원한다. 섹션 좌표 x −1~13, y 2~6, z 2~10의 675개 위치를 갱신 대상으로 표시한다. 각 렌더러가 보이는 지형을 판단하므로 최종 작업 수가 다르다. 이전판과 개선판은 SectionCompiler 반환을, Sodium은 ChunkBuilderMeshingTask 반환을 기록한다. 이 두 지점의 작업 범위가 완전히 같지는 않다.
- **하위 1% FPS**는 실행별로 프레임 간격을 내림차순으로 정렬하고 전체 개수의 1%를 올림한 만큼 잘라 평균 나노초를 구한 뒤 10억을 나눈 값이다. p99는 99백분위 프레임 시간이다. 대표값은 실행별 지표의 중앙값이다. 공통 셰이더 직접 적용은 구성별 5회, 나머지 구성은 각 3회다. 실행별 GC 발생 횟수와 시간은 JVM 관리 빈의 구간 차이이며, 표의 GC 합계에는 해당 구성의 모든 실행이 들어간다. 긴 프레임과 GC 구간도 그대로 포함한다.
- 요청 직후 최장 프레임은 매 요청 직후 100ms 내에 시작한 프레임 중 최장값을 구한 뒤 12회 중앙값을 낸다. 마지막 CPU 작업과 마지막 업로드 제출 시각도 각각 요청별로 계산한다. 업로드 제출은 게임의 지형 업로드 함수가 반환한 시각이다. GPU 완료 펜스와 실제 모니터 표시 시각은 측정하지 않았다.
- [프로파일](src/vescryl/Profile.java)의 CPU 시간과 할당은 각 실행의 마지막 8개 요청에서 집계한다. Java 힙 할당에는 직접 버퍼 본체와 Rust, GPU 메모리가 들어가지 않는다. [부하 기록](observe.py)은 1초 간격으로 시스템 전체 GPU 사용률과 클라이언트 이외 CPU 부하를 추정한다. 백그라운드 작업은 유지했다.

## 셰이더를 구분한 이유

[Iris 1.12.3](https://modrinth.com/mod/iris/version/fvZhQOqk)의 Fabric 메타데이터는 Sodium 0.9.3 이상을 요구한다. [Sodium 0.9.4](https://modrinth.com/mod/sodium/version/WpLMZKBh)가 지형 빌더를 교체하므로 독립 개선판의 Indigo 경로와 동시에 비교할 수 없다.

- `v4fx`와 `sodiumfx`는 [동일한 Forest GLSL](resources/Forest/shaders/forest.glsl)을 [동일한 전체 화면 패스](src/vescryl/Forest.java)에서 실행한다. 한 픽셀에 13개 색상 표본을 사용해 선명도, 밝은 영역 번짐, 색감과 화면 가장자리 밝기를 조정한다. 두 경로 모두 입력 텍스처 복사 비용이 포함된다. 예열 끝에 변한 RGB 표본을 검사하고 측정 중 모든 프레임에 패스가 실행됐는지 확인한다. 이 비교에는 별도의 그림자 지도나 물 반사가 없다.
- `irisfx`는 같은 GLSL을 [Iris의 final 단계](resources/Forest/shaders/final.fsh)로 불러온다. `iris`는 [Complementary Reimagined r5.10.1](https://modrinth.com/shader/complementary-reimagined/version/fokAwHpM)을 기본 HIGH 설정으로 불러온다. 둘 다 Sodium과 Iris를 켠다. 측정 전후에 Iris API로 활성 상태와 선택된 팩 이름을 확인한다. Complementary는 로그에서 HIGH 및 옵션 변경 0건도 확인한다. Iris가 구성하는 렌더링 단계와 버퍼가 다르므로 별도 결과로 해석해야 한다.

## 실행 순서

JDK 25, Rust와 Cargo, Python 3과 psutil, NVIDIA OpenGL 및 X11 호환 환경을 사용했다. 기존 개발용 Minecraft 26.3과 Fabric Loom 캐시, 리소스가 필요하다. `LAB_LOOM_ARGS`로 기존 Loom 클래스 경로 파일을 지정할 수 있다. 배포용 압축 파일에는 Minecraft, 모드 JAR, 외부 셰이더팩, 계정과 월드가 포함되지 않는다. 실행기는 외부 모드와 팩을 사용하기 전에 SHA-512를 검사한다.

```sh
mkdir -p build/mc
cargo fetch --locked
curl -fL 'https://cdn.modrinth.com/data/AANobbMI/versions/WpLMZKBh/sodium-fabric-0.9.4%2Bmc26.3.jar' -o build/mc/sodium.jar
curl -fL 'https://cdn.modrinth.com/data/YL57xq9U/versions/fvZhQOqk/iris-fabric-1.12.3%2Bmc26.3.jar' -o build/mc/iris-fvZhQOqk.jar
curl -fL 'https://cdn.modrinth.com/data/HVnmMxH1/versions/fokAwHpM/ComplementaryReimagined_r5.10.1.zip' -o build/mc/ComplementaryReimagined_r5.10.1.zip
EULA=../cshue-framework/dev/server/run/eula.txt
LAB_EDITS=1 python3 game/run.py --eula "$EULA" --prefix verify4 --check base v4fx
python3 game/analyze.py --check-mesh build/mc/verify4-1-base build/mc/verify4-2-v4fx
LAB_EDITS=1 LAB_MOTION=1 python3 game/run.py --eula "$EULA" --prefix motioncheck --check v4
bash game/series4.sh plain repeat4 "$EULA"
bash game/series4.sh post effect4 "$EULA"
bash game/series4.sh pack packs4 "$EULA"
bash game/series4.sh repeat extra4 "$EULA"
python3 game/study4.py repeat4 effect4 packs4 extra4 --out build/mc/repeated
python3 game/chart4.py build/mc/repeated
```

새 실행에는 기존 디렉터리와 겹치지 않는 접두어를 쓴다. [측정 검증기](study4.py)는 프레임 간격 합계, 월드 렌더 횟수, 동일한 블록 좌표, 실제 로드된 모드, 빌더 작업 수, 변환된 정점과 공유 버퍼 호출, 제출 완료 및 한도 준수를 확인한다. `--check`의 메시 검사는 각 레이어의 정점 바이트 수와 CRC32C를 비교한다. 색상과 깊이, 조명, 투명도까지 완전한 동일성을 증명하는 검사는 아니다.

배포된 측정 자료만 다시 검산할 때는 프로젝트 루트에서 `python3 game/verify4.py`를 실행한다. 게임이나 GPU 없이도 개별 프레임으로 FPS와 중앙값을 검산할 수 있다.
