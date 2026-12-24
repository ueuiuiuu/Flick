<script setup>
import { useToast } from '../composables/useToast.js'

const { message, visible } = useToast()
</script>

<template>
  <!-- 点击未配置入口时出现的轻提示。 -->
  <div
    class="toast"
    id="toast"
    role="status"
    aria-live="polite"
    aria-atomic="true"
    :class="{ 'is-visible': visible }"
  >
    <span class="toast__dot" aria-hidden="true"></span>
    <span class="toast__text">{{ message }}</span>
  </div>
</template>
