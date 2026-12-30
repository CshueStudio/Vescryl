![Vescryl](https://raw.githubusercontent.com/CshueStudio/Vescryl/main/docs/banner.svg)

# Vescryl

**Vescryl**은 Minecraft Java Edition 26.3의 지형 렌더링을 최적화하는 클라이언트 모드입니다. Java와 Rust가 청크 데이터를 같은 메모리에서 처리합니다. 블록을 설치하거나 부수면 변경된 블록과 그 주변의 가시성을 다시 계산합니다.

[다운로드](https://github.com/CshueStudio/Vescryl/releases/latest) · [설치와 셰이더 설정](https://github.com/CshueStudio/Vescryl/blob/main/docs/install.md) · [소스 빌드](https://github.com/CshueStudio/Vescryl/blob/main/docs/build.md) · [문제 신고](https://github.com/CshueStudio/Vescryl/issues)

## 설치

**Minecraft 26.3 · Java 25 · Windows 또는 Linux x86-64**

모드팩에서 사용하는 로더를 확인하고 아래에서 **JAR 하나만** 받으세요.

| 로더 | 기준 버전 | Vescryl 1.0.2 |
| --- | --- | --- |
| Fabric | Loader 0.20.1 + [Fabric API 0.170.0+26.3](https://modrinth.com/mod/fabric-api/version/uim1dISX) | [Fabric용 다운로드](https://github.com/CshueStudio/Vescryl/releases/download/v1.0.2/vescryl-fabric-26.3-1.0.2.jar) |
| NeoForge | 26.3.0.119 | [NeoForge용 다운로드](https://github.com/CshueStudio/Vescryl/releases/download/v1.0.2/vescryl-neoforge-26.3-1.0.2.jar) |
| Forge | 26.3-66.1.14 | [Forge용 다운로드](https://github.com/CshueStudio/Vescryl/releases/download/v1.0.2/vescryl-forge-26.3-1.0.2.jar) |

1. 게임을 종료하고 사용할 프로필의 `mods` 폴더를 엽니다.
2. 기존 Vescryl, Sodium, Iris를 제거하고 내려받은 JAR을 넣습니다. Fabric에서는 위 표의 Fabric API도 함께 설치합니다.
3. 런처에서 해당 프로필을 실행한 뒤 싱글플레이 월드를 열거나 서버에 접속합니다.

서버에는 설치할 필요가 없습니다. 각 JAR에 Windows와 Linux용 렌더링 라이브러리가 포함되어 있습니다.

## 셰이더

**Windows와 Linux에서 오버월드, 네더, 엔드**의 셰이더를 지원합니다. OpenGL 4.5 이상과 [Complementary Reimagined r5.10.1](https://modrinth.com/shader/complementary-reimagined/version/fokAwHpM) 원본 ZIP이 필요합니다.

게임 폴더에 아래 경로로 ZIP을 넣고 다시 실행하면 High 프리셋이 적용됩니다. 차원을 이동할 때마다 Vescryl이 해당 차원의 셰이더로 전환합니다.

```text
shaderpacks/vescryl/ComplementaryReimagined_r5.10.1.zip
```

셰이더 팩은 별도로 받으세요. ZIP을 설치하지 않아도 지형 최적화는 작동합니다. [셰이더 설정과 문제 해결](https://github.com/CshueStudio/Vescryl/blob/main/docs/install.md#셰이더-켜기)

## 라이선스

Vescryl의 소스 코드는 [Mozilla Public License 2.0](https://github.com/CshueStudio/Vescryl/blob/main/LICENSE)으로 공개합니다. 외부 모드와 셰이더 팩에는 각 제작자의 라이선스가 적용됩니다.
