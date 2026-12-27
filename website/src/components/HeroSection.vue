<template>
  <!-- 首屏 -->
  <section class="hero" aria-labelledby="hero-title">
    <div class="hero__glow hero__glow--one" aria-hidden="true"></div>
    <div class="hero__glow hero__glow--two" aria-hidden="true"></div>

    <div class="container hero__grid">
      <div class="hero__copy">
        <p class="eyebrow" data-reveal v-reveal>
          <span class="eyebrow__dot" aria-hidden="true"></span>
          <span>开源 · Windows 任务管理器</span>
          <span class="eyebrow__slash" aria-hidden="true">/</span>
          <span class="mono eyebrow__version">v0.1.0</span>
        </p>

        <h1 class="hero__title" id="hero-title" data-slot="hero-title" data-reveal v-reveal style="--reveal-delay: 80ms">
          把系统，<br>
          <span class="hero__accent">看清</span>也管好。
        </h1>

        <p class="hero__lede" data-slot="hero-lede" data-reveal v-reveal style="--reveal-delay: 160ms">
          <strong>Flick 是一个用 Rust + CPUI 打造的轻量 Windows 任务管理器。</strong>CPU 渲染、无 GPU 依赖，常驻内存约 40–50 MB；<br class="hero__br--mobile">进程、性能与启动项，一屏看清。
        </p>

        <div class="hero__actions" data-reveal v-reveal style="--reveal-delay: 240ms">
          <a class="btn btn--primary" href="#start">
            <span>开始使用</span>
            <svg aria-hidden="true"><use href="#icon-arrow-down"></use></svg>
          </a>
          <a class="btn btn--ghost" href="#features">
            <span>探索亮点</span>
            <svg class="btn__trail" aria-hidden="true"><use href="#icon-arrow-right"></use></svg>
          </a>
        </div>

        <p class="hero__scroll" data-reveal v-reveal style="--reveal-delay: 320ms" aria-hidden="true">
          <span class="mono">SCROLL TO EXPLORE</span>
          <span class="hero__scroll-line"></span>
          <svg><use href="#icon-arrow-down"></use></svg>
        </p>
      </div>

      <!-- 产品主视觉：Flick 进程页面截图 -->
      <div class="hero__visual" data-reveal v-reveal style="--reveal-delay: 180ms">
        <div class="hero__halo" aria-hidden="true"></div>
        <div class="hero__backplate" aria-hidden="true"></div>

        <img
          class="hero-shot"
          src="/assets/images/pid.png"
          width="1346"
          height="849"
          alt="Flick 任务管理器进程页面截图"
          data-slot="hero-screenshot"
        >

        <div class="sticker" aria-hidden="true">
          <svg class="sticker__ring" viewBox="0 0 120 120">
            <defs><path id="sticker-circle" d="M60,60 m-44,0 a44,44 0 1,1 88,0 a44,44 0 1,1 -88,0"></path></defs>
            <text><textPath href="#sticker-circle" startOffset="0">OPEN SOURCE • RUST + CPUI • </textPath></text>
          </svg>
          <svg class="sticker__star"><use href="#icon-spark"></use></svg>
        </div>

        <div class="hero__chip hero__chip--top mono" aria-hidden="true"><span></span>LOW MEMORY · 50 MB</div>
      </div>
    </div>
  </section>
</template>
