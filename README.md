# 云图SealBox

把整个项目交付目录封装进一个可执行文件：接收方双击即可只读查看（全程水印、不落盘），完整导出必须取得交付方针对该设备签发的授权码。支持 Windows 与 macOS。

> 开发中。计划、决策与进度见 [docs/v1](docs/v1/PLAN.md)，界面效果图见 [docs/screenshots/mockups](docs/screenshots/mockups)。

## 当前进度

| 阶段 | 状态 |
| --- | --- |
| M0 计划与效果图 | 完成，效果图已确认 |
| M1 核心库与命令行 | 完成 |
| M2 查看模式（Tauri 2 + Vue 3） | 完成：目录树、PDF/图片/音视频/代码/Markdown 预览、水印、截屏屏蔽、无界面自检 |
| M3 制作模式 | 完成：拖入目录、设置、生成进度与取消、历史记录 |
| M5 导出授权 | 完成：设备指纹/设备密钥、申请码/授权码、授权工具、按目录导出并校验 |
| M4 macOS 交付包 | 完成：通用二进制 `.app`（ad-hoc 签名，任何系统上都能生成），输出 zip |
| M6 Office 预览与加固 | 完成：Word（docx-preview）、Excel（ExcelJS）、PowerPoint（pptx-renderer）、CSV/TSV、多页 TIFF；有效期防时钟回拨 |
| M7 四语言、强制升级、安装包与发布 | 完成：四语言；强制升级在真实 AppImage 中走通「0.1.0 → 强制弹窗 → 下载验签 → 安装 → 重启为 0.1.1」；Release 工作流（草稿） |

## 命令行（开发与自动化用）

```sh
cargo build --release -p seal-cli
seal issuer-init --out issuer.key          # 生成授权工具密钥（测试用），打印公钥
seal pack ./交付目录 -o 交付包.exe --issuer-pub <公钥> [--host 查看器.exe] [--password 密码]
seal pack ./交付目录 -o 交付包-macOS.zip --issuer-pub <公钥> --mac-template sealbox-viewer-macos.app   # Mac 交付包
seal info 交付包.exe                        # 不解锁，查看是否需要密码
seal ls 交付包.exe                          # 列目录
seal cat 交付包.exe 文档/说明.md             # 读取可预览文件
seal verify 交付包.exe [--issuer-key issuer.key]
seal export 交付包.exe -o ./导出 --issuer-key issuer.key
seal request 交付包.exe                      # 本机申请码
seal license --issuer-key issuer.key --request SBX1-… --days 7
seal export-licensed 交付包.exe -o ./导出 --license SBL1-…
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

真实应用（Linux 虚拟显示器中运行「仅查看」交付包）：

| PDF | 图片 |
| --- | --- |
| ![PDF](docs/screenshots/app-linux-pdf.png) | ![图片](docs/screenshots/app-linux-image.png) |

| Word | PowerPoint |
| --- | --- |
| ![Word](docs/screenshots/app-linux-docx.png) | ![PPT](docs/screenshots/app-linux-pptx.png) |

| 申请完整导出（已粘贴授权码） |
| --- |
| ![导出授权](docs/screenshots/app-linux-export-licensed.png) |

生产构建 + 演示数据（`apps/sealbox/scripts/screenshots.mjs`）：

| 浅色 | 深色 |
| --- | --- |
| ![Markdown](docs/screenshots/viewer-markdown-light.png) | ![代码](docs/screenshots/viewer-code-dark.png) |
| ![仅导出文件](docs/screenshots/viewer-export-only-light.png) | ![查看密码](docs/screenshots/viewer-password-dark.png) |
| ![Excel](docs/screenshots/viewer-xlsx-light.png) | ![CSV](docs/screenshots/viewer-csv-dark.png) |
| ![TIFF](docs/screenshots/viewer-tiff-light.png) | ![Word 深色](docs/screenshots/viewer-docx-dark.png) |

多语言（简体中文、繁體中文、English、日本語，默认跟随系统，可在顶栏切换）：

| English | 日本語 | 繁體中文 |
| --- | --- | --- |
| ![英文](docs/screenshots/i18n-en-maker-light.png) | ![日文](docs/screenshots/i18n-ja-export-light.png) | ![繁中](docs/screenshots/i18n-tw-keygen-dark.png) |

窄窗口：![窄屏](docs/screenshots/viewer-narrow-light.png)

| 制作 | 申请导出 |
| --- | --- |
| ![制作](docs/screenshots/maker-config-light.png) | ![申请导出](docs/screenshots/viewer-export-done-light.png) |
| ![授权工具](docs/screenshots/keygen-issue-dark.png) | ![签发记录](docs/screenshots/keygen-log-light.png) |

强制升级演练（真实 AppImage，真实签名密钥，本地 HTTPS 升级源）：

| 0.1.0 启动后强制升级 | 篡改的升级包被拒绝 | 重启后为 0.1.1 |
| --- | --- | --- |
| ![强制升级](docs/screenshots/real-upgrade-required.png) | ![篡改被拒](docs/screenshots/real-upgrade-tampered.png) | ![升级完成](docs/screenshots/real-upgrade-done.png) |

## 发布与升级

1. 仓库 Settings → Secrets → Actions 添加 `TAURI_SIGNING_PRIVATE_KEY`（私钥文件内容）与 `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`。未添加时照常出安装包，但不带升级包，已安装的客户端收不到升级。
2. Actions → **Release** → Run workflow，填版本号（如 `0.2.0`）：
   - `force`：勾选后最低版本 = 本次版本，所有旧版启动即弹出不可关闭的升级窗口；不勾选时最低版本取 `update-policy.json`。
   - `publish`：不勾选只生成草稿 Release，核对附件后在 GitHub 上手动公开。
3. 产物：制作端与授权工具的 Windows 安装包（`-setup.exe`）、macOS（`.dmg`，通用二进制）、Linux（`.AppImage` / `.deb`），以及 `latest.json`、`latest-keygen.json`、`policy.json(.sig)`、`SHA256SUMS.txt`。安装包内带三个平台的「仅查看」模板。
4. 客户端先访问 `github.com/luckySpro/winEncryption/releases/latest/download/`，失败再走 gh-proxy 镜像；策略与升级包都要通过签名校验。撤销强制只能发布更高版本，不删 Release。

没有代码签名：Windows 首次运行会出现 SmartScreen 提示（更多信息 → 仍要运行），macOS 需在「系统设置 → 隐私与安全性」点「仍要打开」。

## 开发

```sh
cd apps/sealbox && pnpm install
pnpm tauri dev                                  # 制作模式；SEALBOX_OPEN=交付包 可直接打开
# 「仅查看」模板（交付包使用的宿主程序）
pnpm build && cargo build --release -p sealbox --no-default-features --features custom-protocol
./交付包 --sealbox-self-check                    # 无界面自检
```

© M&J Group · 473276@qq.com
