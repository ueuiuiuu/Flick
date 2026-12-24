<script setup>
import { ref, nextTick } from 'vue'
import { galleryTabs } from '../data/content.js'

// 当前激活的画面标签（0 起始）。
const active = ref(0)
const tabRefs = ref([])

function setTabRef(el, index) {
  if (el) tabRefs.value[index] = el
}

function activate(index, moveFocus) {
  const count = galleryTabs.length
  active.value = (index + count) % count

  if (moveFocus) {
    nextTick(() => {
      const node = tabRefs.value[active.value]
      if (node) node.focus()
    })
  }
}

// 支持方向键 / Home / End，与原静态页行为一致。
function onTabKeydown(event, index) {
  let nextIndex = null
  if (event.key === 'ArrowRight' || event.key === 'ArrowDown') nextIndex = index + 1
  else if (event.key === 'ArrowLeft' || event.key === 'ArrowUp') nextIndex = index - 1
  else if (event.key === 'Home') nextIndex = 0
  else if (event.key === 'End') nextIndex = galleryTabs.length - 1

  if (nextIndex === null) return
  event.preventDefault()
  activate(nextIndex, true)
}
</script>

<template>
  <!-- 03 / 项目画面（三个截图位）。 -->
  <section class="section showcase" id="preview" aria-labelledby="preview-title">
    <div class="container">
      <header class="section-head" data-reveal v-reveal>
        <span class="section-head__index mono">03</span>
        <span class="section-head__label">让画面自己说话</span>
        <span class="section-head__rule" aria-hidden="true"></span>
        <span class="section-head__meta mono">A LOOK INSIDE</span>
      </header>

      <div class="showcase__intro">
        <h2 class="section-title" id="preview-title" data-reveal v-reveal>
          看一眼，<br>就知道它有多轻。
        </h2>
        <p class="section-lede" data-reveal v-reveal style="--reveal-delay: 100ms">
          这是 Flick 进程页面的实际截图；下面两张卡片介绍性能曲线与设置页。界面以黑白灰为主色，自动适配深色 / 浅色主题。
        </p>
      </div>

      <div class="gallery" data-reveal v-reveal>
        <div class="gallery__tabs" role="tablist" aria-label="项目截图">
          <button
            v-for="(tab, index) in galleryTabs"
            :key="tab.num"
            :ref="(el) => setTabRef(el, index)"
            class="gallery__tab"
            :class="{ 'is-active': active === index }"
            type="button"
            role="tab"
            :id="'tab-' + (index + 1)"
            :aria-selected="String(active === index)"
            :aria-controls="'panel-' + (index + 1)"
            :tabindex="active === index ? 0 : -1"
            @click="activate(index, false)"
            @keydown="onTabKeydown($event, index)"
          >
            <span class="gallery__num mono">{{ tab.num }}</span>
            <span class="gallery__tab-copy">
              <strong>{{ tab.title }}</strong>
              <small>{{ tab.desc }}</small>
            </span>
            <svg class="gallery__tab-arrow" aria-hidden="true"><use href="#icon-arrow-right"></use></svg>
          </button>

          <p class="gallery__note mono">
            <svg aria-hidden="true"><use href="#icon-image"></use></svg>Flick 界面预览
          </p>
        </div>

        <div class="gallery__viewer">
          <div class="screen-frame">
            <div class="screen-frame__bar" aria-hidden="true">
              <span class="traffic"><i></i><i></i><i></i></span>
              <span class="screen-frame__title mono" data-gallery-title>PREVIEW / {{ galleryTabs[active].num }}</span>
              <span class="screen-frame__dots"><i></i><i></i><i></i></span>
            </div>

            <div class="gallery__panels">
              <!-- 画面 01 -->
              <div
                class="gallery__panel"
                :class="{ 'is-active': active === 0 }"
                id="panel-1"
                role="tabpanel"
                aria-labelledby="tab-1"
                data-slot="screenshot-01"
                :hidden="active !== 0"
              >
                <img
                  class="gallery__shot"
                  src="/assets/images/pic.png"
                  width="974"
                  height="620"
                  alt="Flick 任务管理器进程页面截图"
                >
              </div>

              <!-- 画面 02 -->
              <div
                class="gallery__panel"
                :class="{ 'is-active': active === 1 }"
                id="panel-2"
                role="tabpanel"
                aria-labelledby="tab-2"
                data-slot="screenshot-02"
                :hidden="active !== 1"
              >
                <div class="screen-placeholder screen-placeholder--two">
                  <div class="screen-placeholder__grid" aria-hidden="true"></div>
                  <span class="screen-placeholder__index mono" aria-hidden="true">02</span>
                  <div class="screen-placeholder__window" aria-hidden="true">
                    <span class="sw-bar"><i></i><i></i><i></i></span>
                    <span class="sw-body"><i class="sw-side"></i><span class="sw-content"><b></b><b></b><b></b><em></em></span></span>
                  </div>
                  <span class="screen-placeholder__ring" aria-hidden="true"></span>
                  <span class="screen-placeholder__pill mono" aria-hidden="true">PERFORMANCE / 02</span>
                  <div class="screen-placeholder__caption">
                    <span class="mono">PERFORMANCE / 02</span>
                    <strong>性能曲线，一眼掌握</strong>
                  </div>
                  <span class="screen-placeholder__alt mono" aria-hidden="true">60 S HISTORY · 16:10</span>
                </div>
              </div>

              <!-- 画面 03 -->
              <div
                class="gallery__panel"
                :class="{ 'is-active': active === 2 }"
                id="panel-3"
                role="tabpanel"
                aria-labelledby="tab-3"
                data-slot="screenshot-03"
                :hidden="active !== 2"
              >
                <div class="screen-placeholder screen-placeholder--three">
                  <div class="screen-placeholder__grid" aria-hidden="true"></div>
                  <span class="screen-placeholder__index mono" aria-hidden="true">03</span>
                  <div class="screen-placeholder__arches" aria-hidden="true"><i></i><i></i><i></i></div>
                  <svg class="screen-placeholder__star screen-placeholder__star--small" aria-hidden="true"><use href="#icon-spark"></use></svg>
                  <span class="screen-placeholder__pill mono" aria-hidden="true">SETTINGS / 03</span>
                  <div class="screen-placeholder__caption">
                    <span class="mono">SETTINGS / 03</span>
                    <strong>分栏设置、快捷键与三语界面</strong>
                  </div>
                  <span class="screen-placeholder__alt mono" aria-hidden="true">SETTINGS · SHORTCUTS</span>
                </div>
              </div>
            </div>
          </div>
        </div>
      </div>
    </div>
  </section>
</template>
