<script setup>
import { marqueeWords } from '../data/content.js'
</script>

<template>
  <!-- 装饰性滚动字幕：文字集中在 data/content.js 的 marqueeWords。 -->
  <div class="marquee" aria-hidden="true">
    <div class="marquee__band">
      <div class="marquee__track">
        <div class="marquee__group" v-for="copyIndex in 2" :key="copyIndex">
          <template v-for="word in marqueeWords" :key="word + copyIndex">
            <span>{{ word }}</span>
            <svg><use href="#icon-spark"></use></svg>
          </template>
        </div>
      </div>
    </div>
  </div>
</template>
