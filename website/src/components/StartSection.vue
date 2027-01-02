<script setup>
import { startLinks } from '../data/content.js'

// 图标名 -> 原静态页 data-slot 命名。
const slotMap = {
  github: 'link-repository',
  download: 'link-download',
  book: 'link-docs',
  image: 'link-prototype'
}
</script>

<template>
  <!-- 05 / 开始使用。入口分别指向源码仓库、Release、README 与在线原型。 -->
  <section class="start" id="start" aria-labelledby="start-title">
    <div class="container">
      <div class="start__panel" data-reveal v-reveal>
        <span class="start__deco start__deco--ring" aria-hidden="true"></span>
        <span class="start__deco start__deco--star" aria-hidden="true">
          <svg><use href="#icon-spark"></use></svg>
        </span>

        <div class="start__copy">
          <span class="start__kicker mono">05 / 开始使用</span>
          <h2 id="start-title">现在，<br>把 Flick 跑起来。</h2>
          <p>在 GitHub 查看源码、下载最新 release、阅读 README，或直接打开在线原型在浏览器里体验最新界面与交互。</p>
        </div>

        <div class="start__links">
          <a
            v-for="link in startLinks"
            :key="link.num"
            class="start-link"
            :href="link.href"
            target="_blank"
            rel="noopener noreferrer"
            :data-slot="slotMap[link.icon]"
          >
            <span class="start-link__num mono">{{ link.num }}</span>
            <span class="start-link__body">
              <strong>{{ link.title }}</strong>
              <small>{{ link.desc }}</small>
            </span>
            <span class="start-link__icon">
              <svg aria-hidden="true"><use :href="'#icon-' + link.icon"></use></svg>
            </span>
          </a>
        </div>
      </div>
    </div>
  </section>
</template>
