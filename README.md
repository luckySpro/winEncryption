# 云图SealBox

把整个项目交付目录封装进一个可执行文件：接收方双击即可只读查看（全程水印、不落盘），完整导出必须取得交付方针对该设备签发的授权码。支持 Windows 与 macOS。

> 开发中。计划、决策与进度见 [docs/v1](docs/v1/PLAN.md)，界面效果图见 [docs/screenshots/mockups](docs/screenshots/mockups)。

## 当前进度

| 阶段 | 状态 |
| --- | --- |
| M0 计划与效果图 | 完成，效果图待确认 |
| M1 核心库与命令行 | 完成 |
| M2–M7 查看器、制作端、macOS、授权、格式、发布 | 未开始 |

## 命令行（开发与自动化用）

```sh
cargo build --release -p seal-cli
seal issuer-init --out issuer.key          # 生成授权工具密钥（测试用），打印公钥
seal pack ./交付目录 -o 交付包.exe --issuer-pub <公钥> [--host 查看器.exe] [--password 密码]
seal info 交付包.exe                        # 不解锁，查看是否需要密码
seal ls 交付包.exe                          # 列目录
seal cat 交付包.exe 文档/说明.md             # 读取可预览文件
seal verify 交付包.exe [--issuer-key issuer.key]
seal export 交付包.exe -o ./导出 --issuer-key issuer.key
```

## 目录

```
crates/seal-crypto   加密原语：XChaCha20-Poly1305、Argon2id、HKDF、X25519
crates/seal-format   容器格式 SEAL v1：打包、定位、随机读取、校验、导出
crates/seal-cli      命令行 seal
docs/v1              PLAN / DECISIONS / PROGRESS
docs/mockups         界面效果图源文件
```

## 截图

| 制作 | 查看 |
| --- | --- |
| ![制作](docs/screenshots/mockups/maker-config-light.png) | ![查看](docs/screenshots/mockups/viewer-light.png) |
| ![申请导出](docs/screenshots/mockups/export-light.png) | ![授权工具](docs/screenshots/mockups/keygen-dark.png) |

（以上为效果图，正式界面实现后替换为真实截图。）

© M&J Group · 473276@qq.com
