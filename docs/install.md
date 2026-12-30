# Vescryl 설치와 설정

[로더별 다운로드](README.md#설치)에서 Minecraft 26.3 프로필에 맞는 JAR을 선택합니다. 모드팩을 사용한다면 런처에서 해당 인스턴스의 게임 폴더를 여세요. 아래 경로는 모두 이 폴더를 기준으로 합니다.

## 게임 실행

1. 런처에서 Java 25와 사용할 모드 로더를 선택합니다.
2. 게임을 종료하고 `mods`에서 기존 Vescryl, Sodium, Iris를 제거합니다. 이 모드들에 의존하는 애드온이 있다면 함께 확인하세요.
3. `mods`에 Vescryl JAR 하나를 넣습니다. Fabric은 [Fabric API 0.170.0+26.3](https://modrinth.com/mod/fabric-api/version/uim1dISX)이 제공하는 Indigo 렌더러가 필요합니다.
4. 게임을 실행합니다. 지형 최적화는 월드에 들어가면 자동으로 적용됩니다.

기본 지형 최적화는 Windows x86-64와 Linux x86-64에서 사용할 수 있습니다. Rust나 별도의 컴파일러를 설치할 필요가 없습니다.

## 셰이더 켜기

Vescryl 1.0.1의 셰이더 기능은 **Linux x86-64, OpenGL 4.5 이상, 오버월드**에서 Complementary Reimagined r5.10.1의 High 프리셋을 지원합니다. Windows, 다른 차원 및 다른 셰이더 팩에는 이 기능이 적용되지 않습니다.

1. 그래픽 백엔드를 OpenGL로 선택하고 게임을 종료합니다.
2. 시스템에 `/usr/bin/python3`와 `/usr/bin/cpp`가 있는지 확인합니다. Ubuntu에서는 `sudo apt install python3 cpp`로 설치할 수 있습니다.
3. [Complementary Reimagined r5.10.1](https://modrinth.com/shader/complementary-reimagined/version/fokAwHpM)을 받습니다.
4. 게임 폴더 안에 `shaderpacks/vescryl` 폴더를 만듭니다. ZIP의 이름과 내용을 바꾸지 말고 아래 경로에 넣습니다.

```text
shaderpacks/vescryl/ComplementaryReimagined_r5.10.1.zip
```

게임을 다시 실행하고 오버월드에 들어가면 Vescryl이 ZIP의 체크섬을 확인한 뒤 셰이더를 준비합니다. 이 과정에서 `config/vescryl/shaders`에 중간 파일을 생성합니다. 첫 화면이 나타나기까지 시간이 걸릴 수 있습니다.

셰이더를 끄려면 게임을 종료하고 ZIP을 `shaderpacks/vescryl` 밖으로 옮긴 뒤 다시 실행하세요.

## 문제 해결

| 증상 | 확인할 항목 |
| --- | --- |
| 게임이 시작되지 않음 | Minecraft와 로더의 버전, 중복 설치된 JAR, 렌더링 모드 간 충돌을 확인합니다. |
| Fabric에서 Indigo를 찾을 수 없음 | 해당 프로필의 `mods`에 지정된 버전의 Fabric API를 설치합니다. |
| 셰이더가 적용되지 않음 | 운영체제와 OpenGL 버전, ZIP의 경로와 버전, Python과 cpp 설치 여부를 확인합니다. 런처의 작업 디렉터리는 게임 폴더와 같아야 합니다. |
| 셰이더가 플레이 중 꺼짐 | 렌더 거리를 줄이고 게임을 다시 시작합니다. 셰이더 초기화 또는 렌더링에 실패하면 해당 세션에서 기본 화면으로 돌아갑니다. |

문제가 계속되면 [이슈](https://github.com/CshueStudio/Vescryl/issues)에 운영체제, 그래픽카드, 로더 버전과 재현 순서를 알려 주세요. 로그를 첨부할 때는 계정 정보와 서버 주소를 가려 주세요.
