/* 卡片鼠标跟随高光：v-spotlight
   仅在支持精确悬停指针的设备上启用，把鼠标坐标写入 --mx / --my 供 CSS 径向高光使用。 */

export const spotlightDirective = {
  mounted(card) {
    const finePointer =
      window.matchMedia &&
      window.matchMedia('(hover: hover) and (pointer: fine)').matches

    if (!finePointer) return

    card._onSpotlightMove = (event) => {
      const rect = card.getBoundingClientRect()
      card.style.setProperty('--mx', (event.clientX - rect.left).toFixed(1) + 'px')
      card.style.setProperty('--my', (event.clientY - rect.top).toFixed(1) + 'px')
    }

    card.addEventListener('pointermove', card._onSpotlightMove)
  },
  unmounted(card) {
    if (card._onSpotlightMove) {
      card.removeEventListener('pointermove', card._onSpotlightMove)
      delete card._onSpotlightMove
    }
  }
}
