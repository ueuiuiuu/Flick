/* 滚动入场指令：v-reveal
   依赖 CSS 中 .js [data-reveal] 的初始隐藏与 [data-reveal].is-visible 的显现。
   模板里保留 data-reveal 属性，本指令只负责在进入视口时补上 is-visible。 */

let sharedObserver = null

function getObserver() {
  if (sharedObserver) return sharedObserver
  sharedObserver = new IntersectionObserver(
    (entries) => {
      entries.forEach((entry) => {
        if (!entry.isIntersecting) return
        entry.target.classList.add('is-visible')
        sharedObserver.unobserve(entry.target)
      })
    },
    { threshold: 0.12, rootMargin: '0px 0px -6% 0px' }
  )
  return sharedObserver
}

export const revealDirective = {
  mounted(el) {
    const reduceMotion =
      window.matchMedia &&
      window.matchMedia('(prefers-reduced-motion: reduce)').matches

    if (reduceMotion || !('IntersectionObserver' in window)) {
      el.classList.add('is-visible')
      return
    }
    getObserver().observe(el)
  },
  unmounted(el) {
    if (sharedObserver) sharedObserver.unobserve(el)
  }
}
