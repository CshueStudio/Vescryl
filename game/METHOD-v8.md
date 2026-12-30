# V8 비행과 영상 재현

[결과](RESULTS-v8.md) · [V7 기반 구현과 개발 환경](METHOD-high.md) · [비행 검증](verify_flight.py) · [녹화 도구](movie.py)

## 변경한 네 가지

1. **모델 셰이더**. [ModelBridge](src/vescryl/ModelBridge.java)가 월드 렌더링 중 Minecraft의 모델 정점, 텍스처, 조명과 오버레이를 수집한다. [Rust 모델 코드](../shader/src/high/models.rs)는 카메라 기준 좌표를 유지하고 접선과 UV 중심을 계산한다. 모델 묶음을 프레임당 한 번 업로드해 그림자와 본 화면에서 함께 쓴다. 엔티티와 블록 엔티티 프로그램의 출력은 0·3·6·4이고 반투명 엔티티는 13도 쓴다. 팩의 entity.properties와 블록 상태 규칙에서 ID를 얻는다. 모델 호출별 JNI와 Java의 BufferBuilder 생성 비용은 남아 있다.
2. **지형 중복 업로드 제거**. [Pipeline](src/vescryl/Pipeline.java)은 이미 Rust에 전달한 지형의 정점과 인덱스를 다시 복사하는 대신 섹션, 레이어, 수명 확인용 정보만 전달한다. 렌더 스레드에서 유효한 섹션의 표시 준비 상태를 갱신하고 사용하지 않는 기존 투명 인덱스 재업로드를 생략한다. queued는 이 상태 갱신 대기열까지 센다. copied, uploaded, upload_bytes가 0인지 확인하고 별도로 Rust 업로드 수, 그리기 수와 누락 수를 검사한다. bypassed는 원래 Java 경로가 복사했을 입력 크기다. 실제 PCIe 버스 전송량은 측정하지 않았다.
3. **GC 정지 시간**. 두 클라이언트 모두 JDK 25의 ZGC와 초기 2GiB, 최대 4GiB 힙을 쓴다. [실행기](run.py)에서 GC 및 세이프포인트를 기록하고 [집계기](high_report.py)가 비행 시작·종료 시점의 JVM 가동 시간으로 필터링한다. pause_max_ms는 로그의 최대 Pause 구간이다. gc_safepoint_max_ms는 모든 스레드가 멈추기까지 걸린 시간 등을 포함한 ZGC 세이프포인트의 최댓값이다. 원본 gc_count, gc_ms는 MXBean 값으로 동시 수집 작업이 포함될 수 있으므로 정지 시간 비교에는 사용하지 않는다.
4. **추가 팩**. [팩 처리 코드](high_pack.py)가 고정한 Reimagined와 [Unbound r5.10.1](https://modrinth.com/shader/complementary-unbound/version/6R8q1g3h)의 원본 ZIP을 각각 SHA-512로 확인한다. 두 종류에 15개 프로그램을 연결한다. Unbound는 별도 컴파일 캐시와 팩에서 추출한 태양 경로 각도, 구름·물 텍스처를 사용한다. 성능표에는 Reimagined HIGH만 넣는다.

## 범위

Minecraft 26.3 Fabric, NVIDIA OpenGL, 오버월드의 맑은 정오, 1080p에 고정한 실험판이다. 독립판은 Sodium과 Iris를 로드하지 않고 Rust 공유 라이브러리를 JVM에서 호출한다. Java와 GC가 남아 있다. 상용 모드팩, 다른 로더, RTX 5090에서의 성능은 검증하지 않았다.

ModelFeatureRenderer의 텍스처가 있는 ENTITY 형식 쿼드가 대상이다. 외곽선, 일부 장비 광택과 별도 렌더러를 쓰는 효과는 게임 경로를 유지한다. 모델 그림자는 제출된 모델에 한정된다. 블록 엔티티의 특수 애니메이션, 오버레이 색상, 투명도 정렬과 화면 밖 그림자의 일치 여부는 보장하지 않는다. [이전 범위](METHOD-high.md)의 시간, 날씨, 차원, 손, 옵션 UI 제한도 남는다. 같은 프로필을 써도 Iris와 실행하는 패스 및 청크 작업량이 다르다. 결과를 Rust 언어 자체의 효과로 해석할 수 없다.

## 실행 순서

V7과 동일한 로컬 개발 의존성, 원본 팩 ZIP, 셰이더 소스 전처리용 cpp, NVIDIA 드라이버가 필요하다. 아래 경로는 이 워크스페이스 기준이다. 이미 사용한 실행 이름은 새 이름으로 바꾼다. 측정은 녹화를 끄고 실행한다.

~~~sh
LAB_CHECK_IMAGE=1 bash game/fly.sh v8-high comp8 ../cshue-framework/dev/server/run/eula.txt
python3 game/high_report.py comp8 --out game/results-v8
python3 game/verify_flight.py game/results-v8
python3 game/high_chart.py game/results-v8
LAB_FLIGHT=1 LAB_LAPS=1 LAB_CHECK_IMAGE=1 LAB_SERIES8=1 LAB_UNBOUND=1 python3 game/run.py --prefix alt8c --eula ../cshue-framework/dev/server/run/eula.txt v8
python3 game/model_check.py models8b --eula ../cshue-framework/dev/server/run/eula.txt
python3 game/check_v8.py alt8c models8b
LAB_CHECK_IMAGE=1 bash game/fly.sh v8-check confirm8 ../cshue-framework/dev/server/run/eula.txt
python3 game/high_report.py confirm8 --out game/results-v8/final --partial
python3 game/verify_flight.py game/results-v8
~~~

각 클라이언트를 별도 JVM에서 순차 실행한다. 서버에서 날씨와 시간을 고정하고 시작점으로 한 번 이동한다. 12초 예열 후 관전자 플레이어의 이동과 회전을 클라이언트 틱마다 갱신한다. 반지름 96블록, 높이 113~131블록, 한 바퀴 480틱인 코스를 두 바퀴 비행한다. 모델 검증은 별도 월드 사본에서 한 바퀴를 돌며 세 가지 모델 유형과 그림자 제출을 점검한다. 위치, 카메라 이동량, 청크 유입과 유출, 렌더 횟수, 각 프레임 간격을 기록한다. 각 실행에서 가장 느린 1% 또는 0.1%에 해당하는 개수를 올림하고, 이 프레임들의 평균 시간의 역수를 FPS로 표시한다. 실행별 지표의 중앙값을 사용한다. 모든 프레임이 대상이며 1Hz 부하 표본은 전체 시스템에서 클라이언트를 뺀 CPU 사용률 추정치와 시스템 전체 GPU 사용률이다.

## 동영상

~~~sh
bash game/record.sh movie8 ../cshue-framework/dev/server/run/eula.txt
python3 game/movie.py movie8 --dest build/mc
python3 game/verify_movie.py build/mc
~~~

[녹화기](src/vescryl/Movie.java)가 비교용으로 따로 실행한 두 비행의 최종 화면을 초당 최대 60회 읽는다. 프레임마다 카메라 좌표와 게임 프레임 번호를 함께 남긴다. 임시 RGBA 파일에 약 48GB가 필요하다. FFmpeg의 NVENC H.264 인코더를 쓰고 CPU 인코딩은 --software 옵션으로 선택한다.

카메라 X·Z 좌표에서 원형 궤도상의 진행 각도를 구하고 매 출력 시점에 가장 가까운 프레임 쌍과 각 화면을 상대 쪽 위치에 맞춘 두 후보를 구한다. 이전 시점보다 뒤로 가지 않는 후보 중 카메라 각도 차이와 두 화면의 목표 각도 오차 합의 20%를 더한 값이 가장 작은 쌍을 선택한다. 프레임을 합성해 보간하지 않는다. 지연된 구간은 프레임이 반복될 수 있다. 동영상에서 보이는 시간은 코스 기준이며 개별 지연의 실제 길이는 성능표와 프레임 원본에서 확인할 수 있다. FPS는 녹화 중 전체 렌더 프레임의 직전 약 1초 구간을 이용해 0.2초마다 갱신한다. 첫 1초는 누적 구간을 사용하며 첫 표시는 처음 0.2초의 값이다. video-sync.csv.gz에는 선택한 프레임 위치와 FPS가, video-frames.csv.gz에는 녹화 중의 전체 프레임 간격이 있다.
