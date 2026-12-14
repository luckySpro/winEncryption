# 决策记录（只追加）

## D1 技术栈：Tauri 2 + Rust workspace + Vue 3
- 结论：制作端、查看器、授权工具都用 Tauri 2；格式与加密放纯 Rust crate。
- 原因：Windows/macOS 双平台、查看器体积小（系统 WebView）、Rust 负责加密与原生能力，前端复用成熟的网页渲染器（pdf.js 等）。
- 放弃：Electron（查看器单包体积 80MB+）、纯原生 egui（多格式文档渲染缺生态）。

## D2 加密：XChaCha20-Poly1305 分块 + Argon2id + Ed25519/X25519
- 结论：1 MiB 分块独立 AEAD，AAD 绑定包 ID/文件 ID/块序号；不自研算法。
- 原因：支持随机访问与流式播放，可检测篡改与重排。

## D3 查看时明文不落盘
- 结论：查看器通过自定义协议 seal:// 在内存中解密并支持 Range。

（待拍板事项见 PLAN.md 第 11 节，确认后新增决策。）

## D4 制作与查看一体（Dicky 2026-12-14 提出）
- 结论：一个 SealBox 应用，启动时检测到自身带加密数据则进入锁定的查看模式，否则为制作模式。交付包使用同一代码编译出的「仅查看」版本（feature `maker` 关闭）。授权工具保持独立。
- 原因：用户只需装一个程序，操作符合「打开拖入、再打开在应用内查看」；仅查看版本不带打包代码，包更小、接收方不能拿它制作或篡改包。
- 放弃：交付包直接复制完整应用自身（包含制作代码，无安全收益，体积更大）；三合一并入授权工具（签发私钥暴露面过大）。

## D5 v1 暂不做代码签名
- 结论：Windows 不签名（接收方首次需「更多信息 → 仍要运行」）；macOS 用 rcodesign 做 ad-hoc 签名。制作模式预留签名配置。
- 原因：Dicky 目前没有证书。
- 代价：SmartScreen/Gatekeeper 提示、杀毒误报风险更高，写入随包说明。

## D6 查看免授权码，导出需授权码
- 结论：可预览文件只读查看，叠加水印，不需授权码；完整导出需要绑定设备的授权码；不可预览文件只用 K_export 加密。
- 原因：Dicky 确认只读加水印即可；轻量加固无额外依赖。
- 放弃：「严格模式」打包时转 PDF 副本（依赖 LibreOffice，过重）。

## D7 文件预览全部用纯前端开源库
- 结论：pdf.js、docx-preview、ExcelJS、CodeMirror 6、markdown-it；PPTX 在 @aiden0z/pptx-renderer、pptxviewjs、pptx-glimpse 中实测后选一个。按需懒加载。
- 原因：Dicky 要求轻量，不用重方案。
- 放弃：LibreOffice/OnlyOffice/kkFileView 等需要本地或服务端重组件的方案；vue-office 自 2024-12 起少有更新，只作参考。

## D8 导出密钥用 X25519 协商，制作端不持有任何私钥
- 结论：制作端每次打包生成一次性 X25519 密钥，与授权工具公钥协商出 K_export，只把临时公钥写入包头，临时私钥用完即丢。包 ID = SHA-256(临时公钥) 前 16 字节。授权工具凭申请码里的临时公钥重新算出 K_export。
- 原因：制作与查看一体后，制作端会装在很多同事电脑上；原计划 `HKDF(master, package_id)` 需要制作端持有主密钥，泄露面太大。
- 放弃：制作端保存主密钥；制作端维护每个包的密钥数据库再同步给授权工具。

## D9 查看器取数与防护的落地方式
- 结论：`seal://` 自定义协议内存解密、支持 Range（单次 ≤ 8 MiB）；svg/html/代码一律按纯文本返回，SVG 清洗后用 `<img>` 显示，Markdown 禁用原始 HTML 并经 DOMPurify。截屏屏蔽用 Tauri `set_content_protected`。交付包内嵌 `--sealbox-self-check` 无界面自检供 CI 与安装验证。
- 原因：明文不落盘；防止包内文件作为网页执行脚本；跨平台一致。
- 局限：界面层的快捷键/右键/拖出屏蔽只是「不提供入口」，真正边界在 Rust 端没有导出命令。

## D10 授权码不用签名，用「一次性密钥 × 设备公钥」加密导出密钥 + 清单校验值
- 结论：授权码 = 包 ID、设备指纹、签发/过期时间、范围 + 用一次性 X25519 与设备公钥协商密钥加密的 K_export，AAD 覆盖全部字段。目录清单写入 `export_check`，查看器用它确认授权码给出的 K_export 正确。授权码 285 字符、申请码约 175 字符。
- 原因：比 Ed25519 签名方案更短；只有持有设备私钥的那台电脑能解开；改动包 ID/指纹/期限会让解密失败；没有真实 K_export 无法伪造能通过校验值的授权码。
- 局限：已经拿到 K_export 并能逆向的人可以给自己重新封装期限——对他已无意义（文件已可导出）。期限依赖本机时钟。
- 放弃：PLAN 5.3 的 Ed25519 签名授权码。

## D11 设备指纹 = SHA-256(包 ID + 系统机器 ID)，设备密钥存系统保护区
- 结论：机器 ID 用 machine-uid（Windows MachineGuid、macOS IOPlatformUUID、Linux machine-id）；设备私钥 Windows 用 DPAPI、macOS 用钥匙串、Linux 用 0600 文件。
- 原因：重装系统前稳定、无需管理员权限；指纹按包加盐互不关联。
- 放弃：PLAN 5.4 的多硬件项容错匹配（会让申请码变长，收益有限）。重装系统后需重新申请。

## D12 授权工具与主应用共用一套前端
- 结论：`apps/keygen` 是独立的 Tauri 应用（独立标识、独立安装包），前端复用 `apps/sealbox/dist`，以 `mode: issuer` 渲染授权界面。私钥用口令（Argon2id）加密存本机，解锁后 15 分钟自动锁定。

## D13 macOS 交付包：已签名模板 + 改写两个签名哈希
- 结论：Mac 交付包是 `<标题>.app`（打成 zip）。CI 在 macOS 上把「仅查看」通用二进制（arm64 + x86_64）放进模板 `.app`，`Resources/payload.seal` 放空占位文件，用 `codesign -s -` 签名。制作时（Windows/Linux/macOS 均可）换入真实数据、按标题改写 Info.plist、更新 CodeResources 中该文件的哈希，再改写程序签名的特殊槽 1（Info.plist）和槽 3（CodeResources）。查看器在 macOS 上从 `Contents/Resources/payload.seal` 读取数据。
- 原因：Mach-O 签名覆盖整个程序，不能追加数据；ad-hoc 签名没有证书链，只要哈希一致 `codesign --verify --deep --strict` 即通过，未签名或签名不一致的应用在 Apple 芯片上会被系统判为「已损坏」。程序代码一字不改，所以不需要在制作端重新计算代码页哈希。
- 放弃：apple-codesign 库（约 400 个依赖、制作端增加 12 MB）；把数据放在 .app 外面（系统的应用转移机制会让程序找不到）。
- 限制：没有 Developer ID 签名和公证（D5），接收方首次打开需在「系统设置 → 隐私与安全性」中点「仍要打开」。
