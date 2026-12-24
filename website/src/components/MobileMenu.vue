<script setup>
import { onMounted, onBeforeUnmount, watch } from 'vue'
import { mobileNav } from '../data/content.js'
import { useUi } from '../composables/useUi.js'

const { mobileMenuOpen, closeMenu } = useUi()
let desktopQuery = null

function onKeydown(event) {
  if (event.key === 'Escape' && mobileMenuOpen.value) {
    closeMenu()
    const menuButton = document.querySelector('.menu-button')
    if (menuButton) menuButton.focus({ preventScroll: true })
  }
}

function onMenuClick(event) {
  // 点击菜单内任意链接后收起（锚点跳转由浏览器原生处理）。
  if (event.target.closest && event.target.closest('a')) closeMenu()
}

function onDesktopChange(event) {
  if (event.matches) closeMenu()
}

watch(mobileMenuOpen, (open) => {
  document.body.classList.toggle('menu-open', open)
})

onMounted(() => {
  document.addEventListener('keydown', onKeydown)

  desktopQuery = window.matchMedia('(min-width: 861px)')
  if (desktopQuery.addEventListener) {
    desktopQuery.addEventListener('change', onDesktopChange)
  } else if (desktopQuery.addListener) {
    desktopQuery.addListener(onDesktopChange)
  }
})

onBeforeUnmount(() => {
  document.removeEventListener('keydown', onKeydown)
  document.body.classList.remove('menu-open')
  if (desktopQuery) {
    if (desktopQuery.removeEventListener) {
      desktopQuery.removeEventListener('change', onDesktopChange)
    } else if (desktopQuery.removeListener) {
      desktopQuery.removeListener(onDesktopChange)
    }
  }
})
</script>

<template>
  <!-- 移动端菜单（默认隐藏，由 useUi 的 mobileMenuOpen 控制）。 -->
  <div class="mobile-menu" id="mobile-menu" :hidden="!mobileMenuOpen" @click="onMenuClick">
    <nav aria-label="移动端导航">
      <a v-for="item in mobileNav" :key="item.id" :href="'#' + item.id">
        <span class="mono">{{ item.num }}</span>{{ item.label }}
      </a>
    </nav>

    <a class="btn btn--primary mobile-menu__github" href="https://github.com/ueuiuiuu/Flick" target="_blank" rel="noopener noreferrer">
      <svg aria-hidden="true"><use href="#icon-github"></use></svg>
      <span>前往 GitHub</span>
      <svg class="btn__trail" aria-hidden="true"><use href="#icon-arrow-up-right"></use></svg>
    </a>

    <p class="mobile-menu__note">
      在 GitHub 上查看 Flick 的源码、发行版与更新记录。
    </p>
  </div>
</template>
