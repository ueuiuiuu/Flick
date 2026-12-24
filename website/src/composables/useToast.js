import { ref } from 'vue'

// 轻提示全局单例，对应原 main.js 里的 #toast 逻辑。
const message = ref('')
const visible = ref(false)
let timer = null

export function useToast() {
  function show(text) {
    message.value = text
    visible.value = true
    if (timer) window.clearTimeout(timer)
    timer = window.setTimeout(() => {
      visible.value = false
    }, 3200)
  }

  return { message, visible, show }
}
