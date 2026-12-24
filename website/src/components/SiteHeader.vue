<script setup>
import { onMounted, onBeforeUnmount, ref } from 'vue'
import { primaryNav } from '../data/content.js'
import { useTheme } from '../composables/useTheme.js'
import { useUi } from '../composables/useUi.js'

const { theme, toggle, init } = useTheme()
const { mobileMenuOpen, toggleMenu } = useUi()

const scrolled = ref(false)
const activeId = ref('')
let navObserver = null

function updateHeader() {
  scrolled.value = window.scrollY > 24
}

onMounted(() => {
  // 同步一次 meta theme-color / aria 状态（处理首次绘制前已恢复的浅色主题）。
  init()

  updateHeader()
  window.addEventListener('scroll', updateHeader, { passive: true })

  // 滚动监听高亮：让用户知道现在读到哪一节。
  if ('IntersectionObserver' in window) {
    const sectionState = {}
    const sections = primaryNav
      .map((link) => document.getElementById(link.id))
      .filter(Boolean)

    navObserver = new IntersectionObserver(
      (entries) => {
        entries.forEach((entry) => {
          sectionState[entry.target.id] = entry.isIntersecting
        })

        let current = ''
        for (const link of primaryNav) {
          if (sectionState[link.id]) {
            current = link.id
            break
          }
        }
        activeId.value = current
      },
      { rootMargin: '-34% 0px -56% 0px', threshold: 0 }
    )

    sections.forEach((section) => navObserver.observe(section))
  }
})

onBeforeUnmount(() => {
  window.removeEventListener('scroll', updateHeader)
  if (navObserver) navObserver.disconnect()
})
</script>

<template>
  <header class="site-header" id="top" :class="{ 'is-scrolled': scrolled }">
    <div class="container header__inner">
      <a class="brand" href="#top">
        <span class="brand__mark brand__mark--flick" aria-hidden="true">
          <img src="/assets/images/favicon.svg" alt="">
        </span>
        <span class="brand__name" data-slot="brand-name">Flick</span>
        <span class="sr-only">回到顶部</span>
        <span class="brand__meta" aria-hidden="true">RUST + CPUI / 01</span>
      </a>

      <nav class="primary-nav" aria-label="主导航">
        <a
          v-for="link in primaryNav"
          :key="link.id"
          class="nav-link"
          :href="'#' + link.id"
          :class="{ 'is-active': activeId === link.id }"
          :aria-current="activeId === link.id ? 'location' : undefined"
        >{{ link.label }}</a>
      </nav>

      <div class="header__actions">
        <button
          class="icon-button theme-toggle"
          type="button"
          :aria-label="theme === 'dark' ? '切换到浅色模式' : '切换到深色模式'"
          :aria-pressed="theme === 'light'"
          title="切换明暗主题"
          @click="toggle"
        >
          <svg class="theme-icon theme-icon--sun" aria-hidden="true"><use href="#icon-sun"></use></svg>
          <svg class="theme-icon theme-icon--moon" aria-hidden="true"><use href="#icon-moon"></use></svg>
        </button>

        <a class="header__github" href="https://github.com/ueuiuiuu/Flick" target="_blank" rel="noopener noreferrer" aria-label="Flick GitHub 仓库">
          <svg aria-hidden="true"><use href="#icon-github"></use></svg>
          <span>GitHub</span>
        </a>

        <button
          class="menu-button"
          type="button"
          :aria-label="mobileMenuOpen ? '关闭导航菜单' : '打开导航菜单'"
          :aria-expanded="String(mobileMenuOpen)"
          aria-controls="mobile-menu"
          @click="toggleMenu"
        >
          <span></span><span></span>
        </button>
      </div>
    </div>
  </header>
</template>
