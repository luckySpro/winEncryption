import { createApp } from 'vue'
import { locale } from './lib/i18n'
import App from './App.vue'
import { installGuards } from './lib/guard'
import { initTheme } from './lib/theme'
import './styles.css'

initTheme()
installGuards()
document.documentElement.lang = locale.value
createApp(App).mount('#app')
