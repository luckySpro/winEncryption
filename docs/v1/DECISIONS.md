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
