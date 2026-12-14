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
