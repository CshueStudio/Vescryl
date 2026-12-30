# Vescryl 설치와 설정

[로더별 다운로드](README.md#설치)에서 Minecraft 26.3 프로필에 맞는 JAR을 선택합니다. 모드팩을 사용한다면 런처에서 해당 인스턴스의 게임 폴더를 여세요. 아래 경로는 모두 이 폴더를 기준으로 합니다.

## 게임 실행

1. 런처에서 Java 25와 사용할 모드 로더를 선택합니다.
2. 게임을 종료하고 `mods`에서 기존 Vescryl, Sodium, Iris를 제거합니다. 이 모드들에 의존하는 애드온이 있다면 함께 확인하세요.
3. `mods`에 Vescryl JAR 하나를 넣습니다. Fabric은 [Fabric API 0.170.0+26.3](https://modrinth.com/mod/fabric-api/version/uim1dISX)이 제공하는 Indigo 렌더러가 필요합니다.
4. 게임을 실행합니다. 지형 최적화는 월드에 들어가면 자동으로 적용됩니다.

기본 지형 최적화는 Windows x86-64와 Linux x86-64에서 사용할 수 있습니다. Rust나 별도의 컴파일러를 설치할 필요가 없습니다.

## 셰이더 켜기

Vescryl 1.0.2는 **Windows x86-64와 Linux x86-64**에서 OpenGL 4.5 이상을 사용합니다. 지원하는 셰이더 팩은 **Complementary Reimagined r5.10.1**이며 High 프리셋을 적용합니다.

1. 게임의 그래픽 백엔드를 OpenGL로 선택한 뒤 게임을 종료합니다.
2. [Complementary Reimagined r5.10.1](https://modrinth.com/shader/complementary-reimagined/version/fokAwHpM)을 받습니다.
3. 해당 프로필의 게임 폴더에서 `shaderpacks` 안에 `vescryl` 폴더를 만듭니다.
4. ZIP 이름을 유지하고 압축을 풀지 않은 채 다음 경로에 넣습니다.

```text
shaderpacks/vescryl/ComplementaryReimagined_r5.10.1.zip
```

게임을 다시 실행하고 월드에 들어가면 Vescryl이 ZIP의 체크섬을 확인하고 셰이더를 준비합니다. 파일을 처음 읽거나 차원을 이동하는 동안 셰이더 컴파일에 시간이 걸릴 수 있습니다. Python과 외부 전처리기는 필요하지 않습니다.

| 차원 | 셰이더 폴더 | 반영되는 환경 정보 |
| --- | --- | --- |
| 오버월드 | `world0` | 시간대, 날씨, 하늘과 안개의 색 |
| 네더 | `world-1` | 네더 황무지, 진홍빛 숲, 뒤틀린 숲, 영혼 모래 골짜기, 현무암 삼각주의 색 변화 |
| 엔드 | `world1` | 엔드 하늘과 섬광의 밝기 및 방향 |

차원마다 팩을 따로 설치할 필요는 없습니다. 다른 모드가 추가한 차원에서는 게임의 기본 렌더링을 사용합니다.

셰이더를 끄려면 게임을 종료하고 ZIP을 `shaderpacks/vescryl` 밖으로 옮긴 뒤 다시 실행하세요.

## 문제 해결

| 증상 | 확인할 항목 |
| --- | --- |
| 게임이 시작되지 않음 | Minecraft와 로더의 버전, 중복 설치된 JAR, 렌더링 모드 간 충돌을 확인합니다. |
| Fabric에서 Indigo를 찾을 수 없음 | 해당 프로필의 `mods`에 지정된 버전의 Fabric API를 설치합니다. |
| 셰이더가 적용되지 않음 | OpenGL 버전과 ZIP 경로를 확인합니다. 파일 이름 뒤에 `(1)`이 붙었거나 확장자가 `.zip.zip`인지도 확인하세요. |
| 셰이더가 플레이 중 꺼짐 | 렌더 거리를 줄이고 게임을 다시 시작합니다. 특정 차원의 셰이더에 문제가 생기면 해당 차원에서 기본 렌더링으로 돌아갑니다. 다른 지원 차원에서는 셰이더를 계속 사용할 수 있습니다. |

문제가 계속되면 [이슈](https://github.com/CshueStudio/Vescryl/issues)에 운영체제, 그래픽카드, 로더 버전과 재현 순서를 알려 주세요. 로그를 첨부할 때는 계정 정보와 서버 주소를 가려 주세요.
