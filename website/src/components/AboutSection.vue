<template>
  <!-- 01 / 项目主张 -->
  <section class="section about" id="about" aria-labelledby="about-title">
    <div class="container">
      <header class="section-head" data-reveal v-reveal>
        <span class="section-head__index mono">01</span>
        <span class="section-head__label">为什么是 Flick</span>
        <span class="section-head__rule" aria-hidden="true"></span>
        <span class="section-head__meta mono">WHY FLICK</span>
      </header>

      <div class="about__grid">
        <h2 class="about__title" id="about-title" data-slot="about-title" data-reveal v-reveal>
          好的工具，<br>应该<span class="marker">轻巧</span>而清楚。
        </h2>

        <div class="about__copy" data-slot="about-copy" data-reveal v-reveal style="--reveal-delay: 120ms">
          <p class="about__lead"><strong>Flick 想把“任务管理器”做得更轻、更清楚。</strong>不用 Electron，不依赖 GPU，只用一个采样线程和 CPU 绘制的界面。</p>
          <p>它能查看进程分组、CPU / 内存 / 磁盘 / GPU / Wi-Fi 的实时曲线，也能查看服务、启动项与用户；支持可录制快捷键、简体中文 / 繁體中文 / English 三种界面和黑色 / 白色两种应用图标。</p>
          <a class="text-link" href="#features">
            <span>接着看亮点</span>
            <svg aria-hidden="true"><use href="#icon-arrow-right"></use></svg>
          </a>
        </div>
      </div>
    </div>
  </section>
</template>
