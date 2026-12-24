/* FAQ 互斥手风琴：v-faq-group
   现代浏览器已支持 <details name="faq"> 原生互斥，这里再补齐旧浏览器行为：
   某一项展开时，关闭同组其它项。 */

export const faqGroupDirective = {
  mounted(root) {
    const items = Array.from(root.querySelectorAll('.faq-item'))
    root._faqItems = items
    root._onToggle = (event) => {
      const current = event.currentTarget
      if (!current.open) return
      items.forEach((other) => {
        if (other !== current && other.open) other.open = false
      })
    }
    items.forEach((item) => item.addEventListener('toggle', root._onToggle))
  },
  unmounted(root) {
    const items = root._faqItems || []
    items.forEach((item) => item.removeEventListener('toggle', root._onToggle))
  }
}
