import { ref } from 'vue'

// 移动端菜单开关的全局单例，供顶栏按钮与移动菜单面板共享。
const mobileMenuOpen = ref(false)

export function useUi() {
  return {
    mobileMenuOpen,
    openMenu: () => {
      mobileMenuOpen.value = true
    },
    closeMenu: () => {
      mobileMenuOpen.value = false
    },
    toggleMenu: () => {
      mobileMenuOpen.value = !mobileMenuOpen.value
    }
  }
}
