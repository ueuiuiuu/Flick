<script setup>
import { faqItems } from '../data/content.js'
</script>

<template>
  <!-- 04 / 常见问题。 -->
  <section class="section faq" id="faq" aria-labelledby="faq-title">
    <div class="container">
      <header class="section-head" data-reveal v-reveal>
        <span class="section-head__index mono">04</span>
        <span class="section-head__label">把疑问先回答掉</span>
        <span class="section-head__rule" aria-hidden="true"></span>
        <span class="section-head__meta mono">GOOD TO KNOW</span>
      </header>

      <div class="faq__grid">
        <div class="faq__intro">
          <h2 class="section-title" id="faq-title" data-reveal v-reveal>
            还有疑问？<br>答案留在这里。
          </h2>
          <p class="section-lede" data-reveal v-reveal style="--reveal-delay: 100ms">
            关于 Flick 的定位、运行要求、开源许可和反馈渠道，先在这里给出最直接的答案。
          </p>
          <a class="text-link" href="https://github.com/ueuiuiuu/Flick/issues" target="_blank" rel="noopener noreferrer" data-reveal v-reveal style="--reveal-delay: 160ms">
            <span>去 GitHub 反馈问题</span>
            <svg aria-hidden="true"><use href="#icon-arrow-up-right"></use></svg>
          </a>
        </div>

        <div class="accordion" v-faq-group data-reveal v-reveal style="--reveal-delay: 120ms">
          <details
            v-for="item in faqItems"
            :key="item.num"
            class="faq-item"
            name="faq"
            :open="item.open"
          >
            <summary>
              <span class="faq-item__num mono">{{ item.num }}</span>
              <span class="faq-item__q">{{ item.q }}</span>
              <span class="faq-item__icon" aria-hidden="true"></span>
            </summary>
            <div class="faq-item__answer">
              <p>{{ item.a }}</p>
            </div>
          </details>
        </div>
      </div>
    </div>
  </section>
</template>
