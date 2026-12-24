<script setup>
import { ref } from 'vue'
import { footerColumns } from '../data/content.js'

const year = ref(new Date().getFullYear())
</script>

<template>
  <!-- 页脚 -->
  <footer class="site-footer" aria-labelledby="footer-title">
    <div class="container">
      <div class="footer__top">
        <div class="footer__brand">
          <a class="brand" href="#top">
            <span class="brand__mark brand__mark--flick" aria-hidden="true">
              <img src="/assets/images/favicon.svg" alt="">
            </span>
            <span class="brand__name" data-slot="brand-name">Flick</span>
            <span class="sr-only">回到顶部</span>
          </a>

          <h2 class="footer__title" id="footer-title">轻一点，看清整个系统。</h2>
          <p class="footer__desc">Flick —— 用 Rust + CPUI 打造的轻量 Windows 任务管理器，以 Apache License 2.0 开源。</p>
        </div>

        <div class="footer__cols">
          <div class="footer__col" v-for="column in footerColumns" :key="column.title">
            <h3 class="mono">{{ column.title }}</h3>
            <template v-for="link in column.links" :key="link.label">
              <a
                v-if="link.href"
                :href="link.href"
                :target="link.href.startsWith('#') ? undefined : '_blank'"
                :rel="link.href.startsWith('#') ? undefined : 'noopener noreferrer'"
              >{{ link.label }}</a>
              <a v-else href="#" :data-placeholder="link.placeholder">{{ link.label }}</a>
            </template>
          </div>
        </div>
      </div>

      <div class="footer__bottom">
        <p>© <span id="year">{{ year }}</span> Flick · Apache License 2.0</p>
        <p class="footer__made mono"><span></span> RUST + CPUI · LOW MEMORY</p>
        <a class="footer__top-link" href="#top">
          <span>回到顶部</span>
          <svg aria-hidden="true"><use href="#icon-arrow-up"></use></svg>
        </a>
      </div>
    </div>

    <div class="footer__wordmark" aria-hidden="true">FLICK</div>
  </footer>
</template>
