![Vescryl](docs/banner.svg)

# Vescryl

[English](README.md) · [개발 환경과 비행 실측 요약](docs/testing.md)

Vescryl은 [Mozilla Public License 2.0](LICENSE)으로 공개한다. Minecraft, 외부 모드와 셰이더팩은 각자의 라이선스를 따른다.

> 이 문서의 `results` 경로는 실측 자료를 포함한 로컬 묶음을 기준으로 한다. 공개 저장소에서는 [비행 결과 요약](docs/testing.md#flight-benchmarks)을 볼 수 있다.

Vescryl은 Minecraft Java Edition 26.3용 실험적 렌더러다. Java에서 청크와 모델 데이터를 직접 버퍼에 담고, 같은 프로세스에서 Rust로 처리한다. Fabric, NeoForge, Forge의 모드 ID는 모두 `vescryl`이다.

**현재는 개발과 성능 검증용이다.** 테스트 JAR은 창을 숨기고 정해진 비행이 끝나면 게임을 종료한다. 일반 플레이 프로필에는 설치하지 않는다. Linux x86-64, JDK 25, OpenGL 환경에서 시험했다.

## 시작하기

- 게임 없이 Java와 Rust 연결을 확인하려면 JDK 21 이상, Python 3, Cargo가 있는 환경에서 `python3 bench.py verify`를 실행한다.
- 실제 게임에서는 [V13 실행 방법](game/METHOD-v13.md)을 따른다. 로컬 Fabric Loom의 `runClient1` 인수 파일 경로는 `LAB_LOOM_ARGS`로 지정할 수 있다. V13 빌드는 `build/mc/ComplementaryReimagined_r5.10.1.zip`에서 셰이더 설정을 읽으므로 파일을 먼저 준비한다. 로더별 클라이언트는 각 실행 폴더에 생성되며 두 Rust 라이브러리 `vescryl_core`와 `vescryl_shader`를 사용한다.
- [V13 멀티로더와 콘텐츠 모드 비행 실측](game/RESULTS-v13.md)에서 시험 범위와 한계를 확인할 수 있다. 기존 실측 자료는 이름 변경 전 실행 기록이다. Fabric에서 사용한 대형 팩과 NeoForge 및 Forge에서 사용한 콘텐츠 구성은 서로 다르다.
- `python3 tools/package.py`는 소스 검토용 ZIP을 `build/`에 만든다. 로컬 실측 자료까지 묶으려면 `--with-results`를 추가한다. Minecraft, 외부 모드, Complementary 셰이더팩은 별도로 준비한다.

## Java와 Rust 사이의 전송 비용

[Complementary HIGH 독립판과 Sodium + Iris의 비행 실측](game/RESULTS-high.md)

[Rust 셰이더팩 호환성과 Java 힙 할당 실측](game/SHADERS.md)

[두 바퀴 비행에서 측정한 하위 1%와 0.1% FPS](game/RESULTS-flight.md)

[네 가지 최적화와 셰이더를 적용한 하위 1% FPS 실측](game/RESULTS-v4.md)

[후속 실험에서 세 최적화를 함께 적용한 결과](game/RESULTS-v2.md)

기존 Java 클라이언트 안에서 Rust 계산 라이브러리를 호출할 때 드는 비용을 알아보는 독립 실험이다. 런처나 게임에 설치할 필요가 없다. 이 폴더의 소스만 빌드한다.

실제 클라이언트에서의 후속 결과는 [Minecraft 26.3 공유 버퍼와 Sodium 비교](game/README.md)에 정리했다. 아래 수치는 전송·계산 실험에만 해당한다.

## 결론

**셀마다 JNI로 호출하는 방식과 Java 배열을 매번 왕복하는 방식은 이 작업에서 채택하지 않는다.** 한 묶음의 데이터가 처음부터 직접 버퍼에 있고, 계산 결과도 Java 배열로 돌려줄 필요가 없는 경우에만 병렬 Rust 구현을 다음 실험 후보로 남긴다. 기존 코드를 교체하기에는 이르다.

### 전송만 측정

단순 정수 JNI 호출은 JMH 평균으로 Java 21에서 8.05ns, Java 25에서 10.89ns였다. 버퍼 두 개를 넘겨 주소와 범위까지 검사하면 각각 68.89ns와 113.06ns였다. 아래 수치는 Java 21과 25에서 두 번씩 측정한 중앙값 네 개의 최솟값과 최댓값이다. 시스템 부하가 달랐으므로 JDK 간 속도 차이를 판정하는 용도로 쓰지 않는다.

| 편도 크기 | Java 배열 복사 | Java 배열 → 직접 버퍼 + JNI 확인 | JNI 입력·출력 왕복 |
| --- | ---: | ---: | ---: |
| 16 KiB | 1.51~2.26 µs | 1.63~2.57 µs | 2.48~3.99 µs |
| 256 KiB | 23.76~42.87 µs | 24.12~44.84 µs | 40.92~79.11 µs |
| 1 MiB | 100~151 µs | 100~151 µs | 178~277 µs |

### 1 MiB 입력과 1 MiB 출력에 같은 계산까지 포함

시간 단위는 ms이며 각 열은 같은 JVM 안에서 순서를 섞은 경로별 중앙값이다. 직접 버퍼에 결과를 남기는 경로는 호출자가 그 버퍼를 그대로 쓸 수 있어야 한다.

| 경로 | Java 21 1차 | Java 21 2차 | Java 25 1차 | Java 25 2차 |
| --- | ---: | ---: | ---: | ---: |
| Java 단일 | 1.166 | 0.775 | 1.136 | 0.783 |
| 셀마다 JNI 호출 | 3.533 | 2.641 | 3.426 | 2.634 |
| Rust 단일, 직접 버퍼 | 1.211 | 0.824 | 1.184 | 0.826 |
| Java 병렬 | 0.829 | 0.450 | 0.528 | 0.442 |
| Rust 병렬, 직접 버퍼 | 0.530 | 0.280 | 0.391 | 0.280 |
| Rust 병렬, 입력만 복사 | 0.731 | 0.380 | 0.528 | 0.379 |
| Rust 병렬, 입출력 복사 | 0.924 | 0.454 | 0.641 | 0.454 |

같은 실행의 Java 병렬 경로와 비교하면 Rust 병렬 경로는 직접 버퍼에서 중앙 시간이 26~38% 짧았다. 입력만 복사하면 단축 폭이 약 0~16%로 줄고 입출력을 모두 복사하면 1~21% 더 걸렸다. 단일 스레드에서는 직접 버퍼를 써도 이 Rust 구현은 Java보다 4~6% 더 걸렸다.

**끊김은 별도로 봐야 한다.** Java 25 1차의 1 MiB 병렬 작업 P99는 Java 5.28ms, Rust 직접 버퍼 9.95ms였다. 2차는 각각 1.92ms와 1.79ms였다. 네 번의 교차 시험 모두 측정 구간에서 JVM GC가 기록되지 않았다. 높은 P99의 원인은 이 시험만으로 특정할 수 없다. 실제 렌더 스레드에서 결과를 동기적으로 기다리면 지연이 그대로 나타날 수 있다.

## 무엇을 측정했나

- **호출 자체.** [Calls.java](java/vescryl/Calls.java)에서 JMH 1.37이 정수 하나를 증가시켜 반환하는 JNI 호출과 사전 할당한 두 직접 버퍼의 주소·용량·범위를 확인하는 JNI 호출을 잰다. JVM 2개를 순서대로 실행하고 각각 300ms씩 3회 예열 후 300ms씩 5회 측정했다. 호출당 평균이며 버퍼 내용을 읽거나 복사하는 시간은 포함하지 않는다.
- **전송과 계산.** [Paired.java](java/vescryl/Paired.java)에서 매 라운드마다 13개 경로의 실행 순서를 섞는다. 4,096칸짜리 구역을 1개, 16개, 64개씩 처리한다. 한 칸에 입력 4바이트, 결과 4바이트를 쓴다. 32MiB 입력 영역을 순환하며 연속된 배열을 사용한다. 모든 버퍼는 사전 할당한다.
- **작업 내용.** [Java](java/vescryl/Frames.java)와 [Rust](src/lib.rs)가 각 칸의 여섯 이웃을 검사하고 외부에 노출된 면을 6비트로 기록한다. 구역 밖은 빈칸으로 간주한다. 같은 난수 시드로 구멍이 섞인 층을 생성했다. Java의 ForkJoinPool과 Rust의 Rayon은 각각 최대 4개 워커를 쓴다. 작업을 나누는 방식이 달라 언어 자체의 우열을 비교할 수는 없다.
- **정확성.** [Verify.java](java/vescryl/Verify.java)는 0이 아닌 시작 위치부터 결과 전체와 양옆 경계값을 검사한다. 겹친 버퍼와 범위 초과, 잘못된 길이도 검사한다. 두 JDK에서 `-Xcheck:jni`로 통과했다. 측정 중에는 이 옵션을 껐다.
- **한계.** 실제 월드의 객체·팔레트 해석, 모드 콜백, 조명·텍스처, 완전한 메시 생성, GPU 업로드와 화면 출력은 생략했다. 게임 FPS나 전체 JVM의 GC 절감량은 알 수 없다. 측정 중 다른 프로세스가 동작했고, 스레드가 CPU 사용을 기다린 시간도 결과에 포함된다.

## 결과 파일 읽기

Java 21 호출 (`results/jdk21/calls.json`) · 21 1차 (`results/jdk21/paired.csv`) · 21 2차 (`results/jdk21/repeat/paired.csv`) · Java 25 호출 (`results/jdk25/calls.json`) · 25 1차 (`results/jdk25/paired.csv`) · 25 2차 (`results/jdk25/repeat/paired.csv`)

CSV는 작업 한 묶음당 µs 단위다. 1,000µs가 1ms다. 각 실행에서 크기와 처리 방식마다 1,500회씩 측정했다. P50은 중앙값, P99는 99%의 작업이 그 안에 끝났다는 뜻이다. JDK 순서는 1차 21 → 25, 2차 25 → 21이다. 측정 중 GC 횟수는 각 폴더의 `collections.txt`에 기록했다.

| 메서드 | 비용에 포함한 작업 |
| --- | --- |
| `javaCopy` | 힙 배열 사이의 단방향 복사 |
| `packOnly` | Java 배열에서 직접 버퍼에 한 번 쓰고 JNI로 주소 확인 |
| `copyRoundTrip` | JNI에서 배열을 직접 버퍼로 읽고 다른 Java 배열에 그대로 쓰기. 계산 없음 |
| `javaHeap`, `javaParallel` | Java 힙 배열을 읽고 결과도 힙 배열에 쓰기 |
| `jniPerCell` | Java가 이웃을 읽고 칸마다 정수 7개로 Rust 함수를 호출 |
| `rustPerSection` | 이미 채워진 직접 버퍼를 쓰고 구역당 한 번 호출 |
| `rustDirect`, `rustParallel` | 이미 채워진 직접 버퍼를 쓰고 묶음당 한 번 호출 |
| `rustStaged`, `rustStagedParallel` | Java가 힙 배열을 직접 버퍼로 복사한 뒤 Rust가 계산하고 결과는 버퍼에 유지 |
| `rustArrays`, `rustArraysParallel` | Java 입력 배열 복사, Rust 계산, Java 출력 배열로 복사 |

직접 버퍼는 같은 프로세스의 메모리다. Java가 소유하고 호출이 끝날 때까지 다른 스레드가 쓰지 않는다. Rust는 JNI 호출이 끝난 뒤 버퍼 주소를 보관하지 않는다.

## 재현

Linux x86-64, Core i5-12400F, Rust 1.101.0 release, Temurin 21.0.12.1과 OpenJDK 25.0.5.1, G1GC, 힙 256MiB로 실행했다. Python 3, JDK 21 이상, Rust와 Cargo가 필요하다. 첫 빌드는 Maven Central에서 해시를 고정한 JMH 의존성을 받고 Cargo.lock을 사용한다.

```sh
python3 bench.py verify
python3 bench.py calls --out build/my-run
python3 bench.py paired --samples 1500 --out build/my-run
```

다른 JDK를 쓰려면 각 명령에 `--jdk /path/to/jdk`를 추가한다. 재실행 결과는 기본적으로 `build/run`에 기록한다. `python3 bench.py frames`는 각 처리 경로를 별도 JVM에서 순차 측정하는 추가 JMH 검사다. 위 비교표에는 같은 프로세스에서 순서를 섞은 교차 시험을 사용했다.
