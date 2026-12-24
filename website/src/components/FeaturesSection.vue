<template>
  <!-- 02 / 核心亮点（Bento 网格） -->
  <section class="section features" id="features" aria-labelledby="features-title">
    <div class="container">
      <header class="section-head" data-reveal v-reveal>
        <span class="section-head__index mono">02</span>
        <span class="section-head__label">轻巧，但不将就</span>
        <span class="section-head__rule" aria-hidden="true"></span>
        <span class="section-head__meta mono">WHAT'S INSIDE</span>
      </header>

      <div class="features__intro">
        <h2 class="section-title" id="features-title" data-reveal v-reveal>
          轻装运行，<br>该有的都有。
        </h2>
        <p class="section-lede" data-reveal v-reveal style="--reveal-delay: 100ms">
          Flick 把底层 Win32 采样、自绘界面和日常需要的管理功能，装进了常驻 50 MB 以内的小程序里。
        </p>
      </div>

      <div class="bento">
        <article class="feature feature--one" data-reveal data-spotlight v-reveal v-spotlight>
          <div class="feature__visual orbit" aria-hidden="true">
            <span class="orbit__ring orbit__ring--outer"></span>
            <span class="orbit__ring orbit__ring--inner"></span>
            <span class="orbit__sat orbit__sat--one"><i></i></span>
            <span class="orbit__sat orbit__sat--two"><i></i></span>
            <span class="orbit__core"><svg><use href="#icon-spark"></use></svg></span>
            <span class="orbit__caption mono">ORBIT / 01</span>
          </div>
          <div class="feature__content">
            <span class="feature__index mono">亮点 01</span>
            <h3>Rust + CPUI，轻到骨子里</h3>
            <p>CPU 渲染、无 GPU 依赖，常驻工作集约 40–50 MB；一个采样线程按可调频率工作，暂停后不再自动采样。</p>
          </div>
        </article>

        <article class="feature feature--two" data-reveal data-spotlight v-reveal v-spotlight style="--reveal-delay: 100ms">
          <div class="feature__visual stack-art" aria-hidden="true">
            <span class="stack-art__glow"></span>
            <div class="stack-card stack-card--back"><i></i><i></i><i></i></div>
            <div class="stack-card stack-card--mid"><i></i><i></i><i></i></div>
            <div class="stack-card stack-card--front">
              <span class="stack-card__top"><i></i><i></i></span>
              <span class="stack-card__star"><svg><use href="#icon-spark"></use></svg></span>
              <span class="stack-card__bars"><i></i><i></i><i></i><i></i></span>
            </div>
            <span class="stack-art__label mono">DETAIL / 02</span>
          </div>
          <div class="feature__content">
            <span class="feature__index mono">亮点 02</span>
            <h3>真实数据，来自 Windows 原生 API</h3>
            <p>通过 Toolhelp、PSAPI、PDH 与 DXGI 直接采集：进程按应用分组可展开、真实 EXE 图标、专用工作集内存，以及磁盘、GPU 与 Wi-Fi。</p>
          </div>
        </article>

        <article class="feature feature--three" data-reveal data-spotlight v-reveal v-spotlight style="--reveal-delay: 60ms">
          <div class="feature__content">
            <span class="feature__index mono">亮点 03</span>
            <h3>一屏掌握性能</h3>
            <p>CPU、内存、磁盘、GPU、Wi-Fi 五类资源的 60 秒曲线；资源卡片可点选显示/隐藏，页面支持滚动。</p>
          </div>
          <div class="feature__visual signal-art" aria-hidden="true">
            <span class="signal-art__glow"></span>
            <div class="signal-art__bars">
              <i style="--h: 28%"></i><i style="--h: 46%"></i><i style="--h: 38%"></i><i style="--h: 64%"></i><i style="--h: 52%"></i><i style="--h: 82%"></i><i style="--h: 68%"></i><i style="--h: 94%"></i><i style="--h: 72%"></i><i style="--h: 84%"></i><i style="--h: 58%"></i><i style="--h: 68%"></i><i style="--h: 42%"></i><i style="--h: 54%"></i><i style="--h: 30%"></i>
            </div>
            <span class="signal-art__tag mono"><i></i> SIGNAL / 03</span>
          </div>
        </article>

        <article class="feature feature--four" data-reveal data-spotlight v-reveal v-spotlight style="--reveal-delay: 160ms">
          <div class="feature__content">
            <span class="feature__index mono">亮点 04</span>
            <h3>按你的习惯工作</h3>
            <p>17 项可录制快捷键、浅色 / 深色外观、简中 / 繁中 / English 三种语言、黑色 / 白色应用图标；设置保存在本地并跨会话恢复。</p>
          </div>
          <div class="feature__visual mosaic-art" aria-hidden="true">
            <span class="mosaic-art__glow"></span>
            <div class="mosaic">
              <i></i><i class="is-peach"></i><i></i><i class="is-lime"></i><i></i>
              <i class="is-lime"></i><i></i><i class="is-sky"></i><i></i><i class="is-peach"></i>
              <i></i><i class="is-peach"><svg><use href="#icon-spark"></use></svg></i><i></i><i class="is-lime"></i><i></i>
            </div>
            <span class="mosaic-art__caption mono">PIECES / 04</span>
          </div>
        </article>
      </div>
    </div>
  </section>
</template>
