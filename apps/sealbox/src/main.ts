import { createApp } from 'vue'
import App from './App.vue'
import { installGuards } from './lib/guard'
import { initTheme } from './lib/theme'
import './styles.css'

initTheme()
installGuards()
createApp(App).mount('#app')
