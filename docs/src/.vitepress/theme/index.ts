import DefaultTheme from 'vitepress/theme';
import type { Theme } from 'vitepress';
import PluginHeader from './components/PluginHeader.vue';
import PluginGrid from './components/PluginGrid.vue';
import './custom.css';

export default {
	extends: DefaultTheme,
	enhanceApp({ app }) {
		app.component('PluginHeader', PluginHeader);
		app.component('PluginGrid', PluginGrid);
	},
} satisfies Theme;
