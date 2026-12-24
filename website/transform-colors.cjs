/* ==========================================================================
   一次性主题转换脚本（可重复执行）
   1) 把 :root / [data-theme=dark] / [data-theme=light] 三组变量替换为黑白灰令牌
   2) 替换 spotlight 高光的裸 RGB 三元组
   3) 其余所有 hex / rgb / rgba 颜色按“感知亮度”映射为中性灰（保留 alpha 与明暗层次）
   4) 追加少量跨明暗主题装饰块的修正补丁
   运行：node transform-colors.cjs
   ========================================================================== */
const fs = require('fs')
const path = require('path')

const file = path.join(__dirname, 'public', 'assets', 'css', 'style.css')
let css = fs.readFileSync(file, 'utf8')

/* ---------- 1. 黑白灰主题令牌 ---------- */

const ROOT = `:root {
  --font-sans: "Space Grotesk Variable", "Noto Sans SC Variable", "PingFang SC", "Microsoft YaHei", sans-serif;
  --font-mono: "JetBrains Mono Variable", "Noto Sans SC Variable", "Microsoft YaHei", monospace;

  --container: 1240px;
  --header-h: 76px;
  --ease-out: cubic-bezier(0.2, 0.7, 0.2, 1);
  --page-pad: clamp(20px, 4vw, 48px);

  /* 黑白主题：固定插画色统一为中性灰阶，供明暗主题下保持深色的窗口 / 线框共用。 */
  --lime: #ffffff;
  --lime-ink: #111111;
  --peach: #d8d8d8;
  --sky: #c2c2c2;
  --lilac: #e2e2e2;
  --cream: #f2f2f2;
  --win-bg: #0c0c0c;
  --win-line: rgba(255, 255, 255, 0.11);
  --win-soft: rgba(255, 255, 255, 0.06);
  --win-muted: rgba(255, 255, 255, 0.52);
}`

const DARK = `:root,
[data-theme="dark"] {
  color-scheme: dark;

  --bg: #0a0a0a;
  --bg-soft: #101010;
  --surface: #141414;
  --surface-2: #1b1b1b;
  --surface-3: #242424;
  --ink: #f5f5f5;
  --muted: #a3a3a3;
  --faint: #7c7c7c;

  --line: rgba(255, 255, 255, 0.11);
  --line-strong: rgba(255, 255, 255, 0.2);

  --accent: #ffffff;
  --accent-hover: #e2e2e2;
  --accent-ink: #0a0a0a;
  --accent-text: #ffffff;
  --accent-soft: rgba(255, 255, 255, 0.12);
  --accent-glow: rgba(255, 255, 255, 0.22);

  --grid-line: rgba(255, 255, 255, 0.055);
  --glow-one: rgba(255, 255, 255, 0.16);
  --glow-two: rgba(255, 255, 255, 0.06);
  --header-bg: rgba(10, 10, 10, 0.8);

  --shadow-window: 0 64px 110px -42px rgba(0, 0, 0, 0.85), 0 24px 46px -26px rgba(0, 0, 0, 0.55);
  --shadow-gallery: 0 48px 90px -44px rgba(0, 0, 0, 0.82), 0 0 0 6px rgba(255, 255, 255, 0.025);
  --shadow-card: 0 28px 54px -32px rgba(0, 0, 0, 0.65);
  --shadow-chip: 0 12px 26px rgba(0, 0, 0, 0.24);
  --grain-opacity: 0.045;
}`

const LIGHT = `[data-theme="light"] {
  color-scheme: light;

  --bg: #f4f4f4;
  --bg-soft: #ececec;
  --surface: #ffffff;
  --surface-2: #f1f1f1;
  --surface-3: #e3e3e3;
  --ink: #0a0a0a;
  --muted: #5b5b5b;
  --faint: #6d6d6d;

  --line: rgba(10, 10, 10, 0.12);
  --line-strong: rgba(10, 10, 10, 0.2);

  --accent: #0a0a0a;
  --accent-hover: #262626;
  --accent-ink: #ffffff;
  --accent-text: #0a0a0a;
  --accent-soft: rgba(10, 10, 10, 0.06);
  --accent-glow: rgba(10, 10, 10, 0.18);

  --grid-line: rgba(10, 10, 10, 0.06);
  --glow-one: rgba(10, 10, 10, 0.1);
  --glow-two: rgba(10, 10, 10, 0.05);
  --header-bg: rgba(244, 244, 244, 0.84);

  --shadow-window: 0 56px 94px -38px rgba(0, 0, 0, 0.28), 0 22px 38px -26px rgba(0, 0, 0, 0.16);
  --shadow-gallery: 0 48px 86px -44px rgba(0, 0, 0, 0.3), 0 0 0 6px rgba(10, 10, 10, 0.04);
  --shadow-card: 0 30px 50px -34px rgba(0, 0, 0, 0.22);
  --shadow-chip: 0 12px 24px rgba(0, 0, 0, 0.12);
  --grain-opacity: 0.03;
}`

function replaceBlock(source, regex, replacement, name) {
  if (!regex.test(source)) throw new Error('未找到主题块：' + name)
  return source.replace(regex, replacement)
}

css = replaceBlock(css, /:root\s*\{[\s\S]*?\n\}/, ROOT, ':root')
css = replaceBlock(css, /:root,\s*\[data-theme="dark"\]\s*\{[\s\S]*?\n\}/, DARK, 'dark')
css = replaceBlock(css, /\[data-theme="light"\]\s*\{[\s\S]*?\n\}/, LIGHT, 'light')

/* ---------- 2. spotlight 裸 RGB 三元组 -> 中性灰 ---------- */

const spotReplacements = [
  ['rgba(var(--spot, 214, 255, 84),', 'rgba(var(--spot, 128, 128, 128),'],
  ['--spot: 255, 173, 136;', '--spot: 128, 128, 128;'],
  ['--spot: 169, 217, 255;', '--spot: 128, 128, 128;'],
  ['--spot: 200, 187, 255;', '--spot: 128, 128, 128;']
]
for (const [from, to] of spotReplacements) {
  css = css.split(from).join(to)
}

/* ---------- 3. 颜色 -> 感知亮度等价中性灰 ---------- */

function luminance(r, g, b) {
  return Math.round(0.2126 * r + 0.7152 * g + 0.0722 * b)
}

function hexToGray(match) {
  let h = match.slice(1)
  let alpha = null
  if (h.length === 3 || h.length === 4) {
    h = h.split('').map((c) => c + c).join('')
  }
  if (h.length === 8) {
    alpha = h.slice(6, 8)
    h = h.slice(0, 6)
  }
  const r = parseInt(h.slice(0, 2), 16)
  const g = parseInt(h.slice(2, 4), 16)
  const b = parseInt(h.slice(4, 6), 16)
  const y = luminance(r, g, b)
  let out = '#' + [y, y, y].map((v) => v.toString(16).padStart(2, '0')).join('')
  if (alpha) out += alpha
  return out
}

css = css.replace(/#[0-9a-fA-F]{3,8}\b/g, hexToGray)

css = css.replace(/rgba?\(([^)]*)\)/g, (full, inner) => {
  const parts = inner.split(',').map((s) => s.trim())
  if (parts.length < 3) return full
  const r = parseFloat(parts[0])
  const g = parseFloat(parts[1])
  const b = parseFloat(parts[2])
  if ([r, g, b].some((n) => Number.isNaN(n))) return full // 含 var(...) 的嵌套表达式保持不动
  const y = luminance(r, g, b)
  if (parts[3] !== undefined) return `rgba(${y}, ${y}, ${y}, ${parts[3]})`
  return `rgb(${y}, ${y}, ${y})`
})

/* ---------- 4. 跨主题装饰块修正补丁 ---------- */

const PATCH_MARKER = 'MONOCHROME_PATCH_VUE'
const PATCH = `
/* ============================================================
   ${PATCH_MARKER}：黑白主题补充修正
   - mosaic 页面级装饰色块改为跟随明暗主题翻转的灰阶
   - 窗口三色点改为三档中性灰
   ============================================================ */
.mosaic i.is-lime { background: var(--accent); }
.mosaic i.is-peach { background: var(--surface-3); }
.mosaic i.is-sky { background: var(--muted); }
.mosaic svg { color: var(--ink); }

.traffic i:nth-child(1) { background: #8c8c8c; }
.traffic i:nth-child(2) { background: #b6b6b6; }
.traffic i:nth-child(3) { background: #e0e0e0; }
`

if (!css.includes(PATCH_MARKER)) {
  css = css.replace(/\s*$/, '') + '\n' + PATCH
}

fs.writeFileSync(file, css, 'utf8')

/* ---------- 5. 校验：统计仍带彩色饱和度的字面颜色 ---------- */

const remain = fs.readFileSync(file, 'utf8')
const colored = []
const colorRe = /#([0-9a-fA-F]{6})\b|rgba?\((\d+),\s*(\d+),\s*(\d+)/g
let m
while ((m = colorRe.exec(remain))) {
  let r, g, b
  if (m[1]) {
    r = parseInt(m[1].slice(0, 2), 16)
    g = parseInt(m[1].slice(2, 4), 16)
    b = parseInt(m[1].slice(4, 6), 16)
  } else {
    r = Number(m[2]); g = Number(m[3]); b = Number(m[4])
  }
  const max = Math.max(r, g, b)
  const min = Math.min(r, g, b)
  if (max - min > 14) colored.push(m[0])
}

console.log('TRANSFORM_DONE')
console.log('remaining saturated literals:', colored.length)
if (colored.length) console.log(colored.slice(0, 20).join('\n'))
