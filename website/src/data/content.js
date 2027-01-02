/* ==========================================================================
   Flick 官网内容数据
   把文案 / 导航 / 问答 / 截图标签 / 入口链接集中在这里，改内容不必翻模板。
   ========================================================================== */

const REPO_URL = 'https://github.com/ueuiuiuu/Flick'
const RELEASES_URL = 'https://github.com/ueuiuiuu/Flick/releases'
const ISSUES_URL = 'https://github.com/ueuiuiuu/Flick/issues'
const LICENSE_URL = 'https://github.com/ueuiuiuu/Flick/blob/main/LICENSE'
const README_URL = 'https://github.com/ueuiuiuu/Flick#readme'

export const primaryNav = [
  { id: 'about', label: '关于' },
  { id: 'features', label: '亮点' },
  { id: 'preview', label: '画面' },
  { id: 'faq', label: '问答' }
]

export const mobileNav = [
  { id: 'about', num: '01', label: '关于' },
  { id: 'features', num: '02', label: '亮点' },
  { id: 'preview', num: '03', label: '画面' },
  { id: 'faq', num: '04', label: '问答' },
  { id: 'start', num: '05', label: '开始使用' }
]

export const marqueeWords = [
  'RUST + CPUI',
  'OPEN SOURCE',
  'LOW MEMORY',
  'WINDOWS TASK MANAGER'
]

export const galleryTabs = [
  {
    num: '01',
    title: '进程总览',
    desc: '按应用分组、可展开的进程列表，实时显示 CPU 与专用工作集内存。'
  },
  {
    num: '02',
    title: '性能曲线',
    desc: 'CPU、内存、磁盘、GPU 与 Wi-Fi 的 60 秒曲线，资源可按需显示。'
  },
  {
    num: '03',
    title: '设置与快捷键',
    desc: '分栏设置页、可录制快捷键、三语界面与黑白应用图标。'
  }
]

export const faqItems = [
  {
    num: '01',
    q: 'Flick 是什么？',
    a: 'Flick 是一个用 Rust + CPUI 编写的 Windows 任务管理器：CPU 渲染、不依赖 GPU，常驻工作集约 40–50 MB。它实时展示进程、CPU、内存、磁盘、GPU、Wi-Fi、服务、启动项与用户，并支持结束进程、运行新任务和切换窗口。',
    open: true
  },
  {
    num: '02',
    q: '如何开始使用？',
    a: '要求 Windows 10/11 x64。到 GitHub Releases 下载 Flick.exe 直接运行；也可以克隆仓库后执行 cargo build --release -p flick-task-manager。需要管理系统进程时，以管理员身份运行可以操作更多对象。不想安装的话，可直接打开「在线原型」在浏览器里体验最新界面。',
    open: false
  },
  {
    num: '03',
    q: '它是开源的吗？',
    a: '是的，Flick 采用 Apache License 2.0。应用图标基于 winc App Logo（Apache-2.0）改造为字母 F，繁体中文转换使用 OpenCC 数据（Apache-2.0），许可全文与归属声明见仓库的 LICENSE 与 NOTICE。欢迎提交 Issue 和 PR。',
    open: false
  },
  {
    num: '04',
    q: '遇到问题去哪里反馈？',
    a: '到 GitHub Issues 提交问题，并附上 Windows 版本、复现步骤和截图；涉及界面时请说明主题、语言与图标样式，能更快定位问题。',
    open: false
  }
]

export const startLinks = [
  {
    num: '01',
    title: 'GitHub 仓库',
    desc: '查看 Flick 源码并 Star 支持',
    icon: 'github',
    href: REPO_URL
  },
  {
    num: '02',
    title: '获取成品',
    desc: '下载最新 release 的 Flick.exe',
    icon: 'download',
    href: RELEASES_URL
  },
  {
    num: '03',
    title: '阅读文档',
    desc: 'README 中的使用说明、快捷键与构建步骤',
    icon: 'book',
    href: README_URL
  },
  {
    num: '04',
    title: '在线原型',
    desc: '无需安装，在浏览器里体验最新 Flick 界面',
    icon: 'image',
    href: '/Flick/prototype/task-manager.html'
  }
]

export const footerColumns = [
  {
    title: '浏览',
    links: [
      { label: '关于', href: '#about' },
      { label: '亮点', href: '#features' },
      { label: '画面', href: '#preview' },
      { label: '问答', href: '#faq' }
    ]
  },
  {
    title: '资源',
    links: [
      { label: '源码仓库', href: REPO_URL },
      { label: '发行版本', href: RELEASES_URL },
      { label: '使用文档', href: README_URL },
      { label: '在线原型', href: '/Flick/prototype/task-manager.html' },
      { label: 'Apache-2.0 许可', href: LICENSE_URL }
    ]
  },
  {
    title: '项目',
    links: [
      { label: '问题反馈', href: ISSUES_URL },
      { label: '项目主页', href: REPO_URL },
      { label: '官网', href: 'https://ueuiuiuu.github.io/Flick/' },
      { label: '开始使用', href: '#start' }
    ]
  }
]
