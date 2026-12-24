import { createApp } from 'vue'
import App from './App.vue'

import { revealDirective } from './directives/reveal.js'
import { spotlightDirective } from './directives/spotlight.js'
import { faqGroupDirective } from './directives/faqGroup.js'

// 全局样式表在 index.html 中通过 <link rel="stylesheet" href="/assets/css/style.css"> 引入，
// 字体与图片均位于 public/assets，保持原静态站的目录与 url() 相对关系。
const app = createApp(App)

app.directive('reveal', revealDirective)
app.directive('spotlight', spotlightDirective)
app.directive('faq-group', faqGroupDirective)

app.mount('#app')
