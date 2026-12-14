发布时由 CI 放入各平台的「仅查看」模板（不提交到仓库）：

- `sealbox-viewer-windows-x64.exe`
- `sealbox-viewer-linux-x64`
- `sealbox-viewer-macos.app.zip`（已 ad-hoc 签名的通用二进制 .app）

开发时制作端会回退使用 `target/release/sealbox`（本机平台的仅查看构建）。
