<script setup>
import { onMounted, onBeforeUnmount } from 'vue'

import IconSprite from './components/IconSprite.vue'
import SiteHeader from './components/SiteHeader.vue'
import MobileMenu from './components/MobileMenu.vue'
import HeroSection from './components/HeroSection.vue'
import MarqueeStrip from './components/MarqueeStrip.vue'
import AboutSection from './components/AboutSection.vue'
import FeaturesSection from './components/FeaturesSection.vue'
import ShowcaseSection from './components/ShowcaseSection.vue'
import FaqSection from './components/FaqSection.vue'
import StartSection from './components/StartSection.vue'
import SiteFooter from './components/SiteFooter.vue'
import ToastHost from './components/ToastHost.vue'

import { useToast } from './composables/useToast.js'

const { show } = useToast()

// 若以后新增尚未配置的入口，点击时给出提示而不是跳到空锚点。
function onDocumentClick(event) {
  const target = event.target
  const placeholder = target && target.closest && target.closest('a[data-placeholder]')
  if (!placeholder) return
  event.preventDefault()
  const label = placeholder.getAttribute('data-placeholder') || '该入口'
  show('「' + label + '」暂未配置链接。')
}

onMounted(() => {
  document.addEventListener('click', onDocumentClick)
})

onBeforeUnmount(() => {
  document.removeEventListener('click', onDocumentClick)
})
</script>

<template>
  <IconSprite />

  <a class="skip-link" href="#main">跳到主要内容</a>

  <SiteHeader />
  <MobileMenu />

  <main id="main">
    <HeroSection />
    <MarqueeStrip />
    <AboutSection />
    <FeaturesSection />
    <ShowcaseSection />
    <FaqSection />
    <StartSection />
  </main>

  <SiteFooter />
  <ToastHost />
</template>
