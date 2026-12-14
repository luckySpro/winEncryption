// 生成演示数据并对生产构建截图（浅色、深色、窄屏），输出到 docs/screenshots。
// 用法：pnpm build && node scripts/screenshots.mjs（需先 node scripts/screenshots.mjs --demo 生成演示数据再 build）
import { copyFileSync, mkdirSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { spawn } from 'node:child_process'
import { createRequire } from 'node:module'

const require = createRequire(import.meta.url)
const { chromium } = require('playwright')
const here = import.meta.dirname
const demo = join(here, '..', 'public', 'demo')
const out = join(here, '..', '..', '..', 'docs', 'screenshots')

async function makeDemo(browser) {
  mkdirSync(demo, { recursive: true })
  const p = await browser.newPage()
  const para = '系统采用分层架构，由数据采集层、平台服务层和业务应用层组成。各层之间通过标准接口通信，便于独立部署与扩展。平台服务层提供统一的身份认证、数据治理与消息总线能力。'
  const pages = Array.from({ length: 6 }, (_, i) => `<section style="page-break-after:always">
    <h1 style="text-align:center;font-family:serif">总体设计说明书</h1><p style="text-align:center;color:#555">华东片区二期 · 第 ${i + 1} 章</p>
    <h2>${i + 1}.1 总体架构</h2><p>${para}</p><p>${para}</p>
    <h2>${i + 1}.2 部署规模</h2><table border="1" cellpadding="6" style="border-collapse:collapse;width:100%"><tr><th>节点</th><th>数量</th><th>配置</th></tr>
    <tr><td>应用服务器</td><td>6</td><td>16C / 64G</td></tr><tr><td>数据库</td><td>3</td><td>32C / 256G</td></tr><tr><td>采集网关</td><td>24</td><td>4C / 8G</td></tr></table>
    <h2>${i + 1}.3 接口约定</h2><p>所有对外接口使用 HTTPS，请求与响应统一采用 JSON 编码，时间字段使用 ISO 8601 格式。</p></section>`).join('')
  await p.setContent(`<html><body style="font-family:'WenQuanYi Zen Hei',sans-serif;padding:24px;font-size:14px;line-height:1.8">${pages}</body></html>`)
  await p.pdf({ path: join(demo, 'design.pdf'), format: 'A4', margin: { top: '20mm', bottom: '20mm', left: '18mm', right: '18mm' } })
  await p.setViewportSize({ width: 1200, height: 800 })
  await p.setContent(`<html><body style="margin:0;background:linear-gradient(160deg,#8ABCD1,#2E5D4A 60%,#1A3B2E)">
    <svg width="1200" height="800"><circle cx="980" cy="160" r="70" fill="#F8C471"/><path d="M0 620 L260 380 L460 560 L700 300 L1000 600 L1200 460 L1200 800 L0 800Z" fill="#1A3B2E"/>
    <rect x="300" y="520" width="180" height="140" fill="#F5F0E6"/><rect x="520" y="480" width="240" height="180" fill="#EEF7F2"/><text x="40" y="760" font-size="28" fill="#FFFEF8" font-family="sans-serif">华东二期 · 3# 泵站现场</text></svg></body></html>`)
  await p.screenshot({ path: join(demo, 'photo.png') })
  await p.close()
  writeFileSync(join(demo, 'deploy.md'), `# 部署说明\n\n本文档说明 **华东二期** 平台在生产环境的部署步骤。\n\n## 1. 环境要求\n\n| 组件 | 版本 | 说明 |\n| --- | --- | --- |\n| 操作系统 | Ubuntu 24.04 | 64 位 |\n| 数据库 | PostgreSQL 17 | 主从 |\n| 网关 | 1.8.2 | 见 \`02-源代码/gateway\` |\n\n## 2. 部署步骤\n\n1. 初始化数据库并导入基础数据；\n2. 修改 \`config.json\` 中的连接地址；\n3. 启动网关服务：\n\n\`\`\`bash\n./gateway --config config.json\n\`\`\`\n\n> 注意：生产环境必须启用 HTTPS，证书由甲方统一签发。\n\n## 3. 验收\n\n- 所有接口返回 200；\n- 采集网关在线率 ≥ 99%。\n`)
  writeFileSync(join(demo, 'main.rs'), `//! 采集网关入口\nuse std::net::SocketAddr;\n\nmod config;\nmod collector;\n\n#[tokio::main]\nasync fn main() -> anyhow::Result<()> {\n    let cfg = config::load("config.json")?;\n    let addr: SocketAddr = cfg.listen.parse()?;\n    tracing::info!(%addr, "网关启动");\n\n    // 每 5 秒采集一次泵站数据\n    let mut ticker = tokio::time::interval(cfg.interval());\n    loop {\n        ticker.tick().await;\n        for station in &cfg.stations {\n            if let Err(e) = collector::poll(station).await {\n                tracing::warn!(station = %station.id, error = %e, "采集失败");\n            }\n        }\n    }\n}\n`)
  writeFileSync(join(demo, 'config.json'), JSON.stringify({ listen: '0.0.0.0:8080', interval_secs: 5, stations: [{ id: 'PS-03', host: '10.2.3.14', port: 502 }, { id: 'PS-07', host: '10.2.3.18', port: 502 }] }, null, 2))
  // Office/TIFF 样例由 scripts/make-office-samples.py 生成并随仓库提交
  for (const [f, to] of [['施工说明.docx', 'sample.docx'], ['工程量清单.xlsx', 'sample.xlsx'], ['设备清单.csv', 'sample.csv'], ['扫描图纸.tif', 'sample.tif'], ['交付汇报.pptx', 'sample.pptx']]) copyFileSync(join(here, 'samples', f), join(demo, to))
  writeFileSync(join(demo, 'readme.txt'), '二期交付-华东项目\n交付日期：2026-12-14\n如有疑问请联系项目经理。\n')
}

async function shots(browser) {
  mkdirSync(out, { recursive: true })
  const server = spawn('npx', ['vite', 'preview', '--port', '4173', '--strictPort'], { cwd: join(here, '..'), stdio: 'ignore' })
  await new Promise((r) => setTimeout(r, 2500))
  const list = [
    ['viewer-pdf', '?mode=viewer', 1360, 860, '总体设计说明书 v3.2.pdf'],
    ['viewer-markdown', '?mode=viewer', 1360, 860, '部署说明.md'],
    ['viewer-code', '?mode=viewer', 1360, 860, 'main.rs'],
    ['viewer-image', '?mode=viewer', 1360, 860, '现场照片.png'],
    ['viewer-export-only', '?mode=viewer', 1360, 860, '管网总图.dwg'],
    ['viewer-docx', '?mode=viewer', 1360, 860, '施工说明.docx'],
    ['viewer-xlsx', '?mode=viewer', 1360, 860, '工程量清单.xlsx'],
    ['viewer-csv', '?mode=viewer', 1360, 860, '设备清单.csv'],
    ['viewer-tiff', '?mode=viewer', 1360, 860, '扫描图纸.tif'],
    ['viewer-pptx', '?mode=viewer', 1360, 860, '交付汇报.pptx'],
    ['viewer-password', '?mode=viewer&pw=1', 1360, 860, null],
    ['viewer-export-request', '?mode=viewer&export=1', 1360, 860, null],
    ['viewer-export-progress', '?mode=viewer&export=1&licensed=1&exporting=1', 1360, 860, null],
    ['viewer-export-done', '?mode=viewer&export=1&licensed=1&exported=1', 1360, 860, null],
    ['keygen-issue', '?mode=issuer&filled=1', 1360, 860, null],
    ['keygen-log', '?mode=issuer&tab=log', 1360, 860, null],
    ['keygen-key', '?mode=issuer&tab=key', 1360, 860, null],
    ['keygen-locked', '?mode=issuer&kg=locked', 1360, 860, null],
    ['keygen-setup', '?mode=issuer&kg=new', 1360, 860, null],
    ['maker-home', '?mode=maker', 1360, 860, null],
    ['maker-config', '?mode=maker&stage=config', 1360, 860, null],
    ['maker-progress', '?mode=maker&stage=progress', 1360, 860, null],
    ['maker-history', '?mode=maker&tab=history', 1360, 860, null],
    ['maker-settings', '?mode=maker&tab=settings', 1360, 860, null],
    ['update-required', '?mode=maker&update=required', 1360, 860, null],
    ['update-optional', '?mode=maker&update=optional', 1360, 860, null],
    ['update-required-en', '?mode=issuer&update=required&lang=en', 1360, 860, null],
    ['i18n-en-maker', '?mode=maker&stage=config&lang=en', 1360, 860, null],
    ['i18n-ja-export', '?mode=viewer&export=1&lang=ja', 1360, 860, null],
    ['i18n-tw-keygen', '?mode=issuer&filled=1&lang=zh-TW', 1360, 860, null],
  ]
  const overflow = []
  for (const th of ['light', 'dark']) {
    for (const [name, qs, w, h, click] of list) {
      const p = await browser.newPage({ viewport: { width: w, height: h }, deviceScaleFactor: 2 })
      await p.goto(`http://localhost:4173/${qs}&theme=${th}${qs.includes("lang=") ? "" : "&lang=zh-CN"}`)
      await p.waitForTimeout(800)
      if (click) {
        await p.getByText('02-源代码').first().click().catch(() => {})
        await p.getByText('gateway').first().click().catch(() => {})
        await p.getByText('03-汇报材料').first().click().catch(() => {})
        await p.getByText(click, { exact: true }).first().click()
        await p.waitForTimeout(1200)
      } else await p.waitForTimeout(qs.includes('update=') ? 4200 : 1500)
      overflow.push(...(await p.evaluate((n) => [...document.querySelectorAll('body *')]
        .filter((e) => e.scrollWidth > e.clientWidth + 1 && getComputedStyle(e).overflowX === 'visible')
        .map((e) => `${n}: <${e.tagName.toLowerCase()} class="${e.className}">`), name)))
      await p.screenshot({ path: join(out, `${name}-${th}.png`) })
      await p.close()
    }
  }
  for (const [name, w, qs] of [['viewer-narrow', 420, 'mode=viewer'], ['maker-narrow', 420, 'mode=maker&stage=config']]) {
    const p = await browser.newPage({ viewport: { width: w, height: 860 }, deviceScaleFactor: 2 })
    await p.goto(`http://localhost:4173/?${qs}&theme=light&lang=zh-CN`)
    await p.waitForTimeout(2000)
    await p.screenshot({ path: join(out, `${name}-light.png`) })
    await p.close()
  }
  server.kill()
  console.log(overflow.length ? '越界元素：\n' + [...new Set(overflow)].join('\n') : '无越界元素')
}

const browser = await chromium.launch()
if (process.argv.includes('--demo')) await makeDemo(browser)
else await shots(browser)
await browser.close()
