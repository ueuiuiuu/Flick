import { ref } from 'vue'

// 模块级单例：整个应用共享同一个主题状态。
// 初始值由 index.html 内联脚本在首次绘制前写入 <html data-theme>，避免闪白。
const theme = ref(
  document.documentElement.dataset.theme === 'light' ? 'light' : 'dark'
)

// 浏览器地址栏 / 系统 UI 颜色，与黑白主题的页面底色保持一致。
const META_COLOR = {
  dark: '#0a0a0a',
  light: '#f4f4f4'
}

function apply(next, persist) {
  theme.value = next
  document.documentElement.dataset.theme = next

  const meta = document.getElementById('theme-color')
  if (meta) meta.setAttribute('content', META_COLOR[next] || META_COLOR.dark)

  if (persist) {
    try {
      localStorage.setItem('flick-theme', next)
    } catch (error) {
      /* 隐私模式等场景下忽略写入失败 */
    }
  }
}

export function useTheme() {
  return {
    theme,
    init: () => apply(theme.value, false),
    toggle: () => apply(theme.value === 'dark' ? 'light' : 'dark', true)
  }
}
