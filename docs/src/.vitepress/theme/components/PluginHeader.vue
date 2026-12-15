<script setup lang="ts">
import { computed } from 'vue';
import { useData } from 'vitepress';
import { pluginBySlug } from '../../plugins';

const props = defineProps<{ slug?: string }>();
const { page } = useData();

const plugin = computed(() => pluginBySlug(props.slug ?? page.value.relativePath.replace(/^api-reference\//, '').replace(/\.md$/, '')));

const platformLabels: Record<string, string> = { ios: 'iOS', android: 'Android', windows: 'Windows', xbox: 'Xbox', linux: 'Linux' };
const frameworkLabels: Record<string, string> = { core: 'Core', angular: 'Angular', vue: 'Vue', react: 'React', svelte: 'Svelte' };
</script>

<template>
	<div v-if="plugin" class="plugin-header">
		<p class="plugin-header__description">{{ plugin.description }}</p>
		<div class="plugin-header__meta">
			<a :href="`https://www.npmjs.com/package/${plugin.pkg}`" target="_blank" rel="noreferrer">
				<img :src="`https://img.shields.io/npm/v/${plugin.pkg}?label=npm&color=3b6cff`" :alt="`${plugin.pkg} on npm`" />
			</a>
			<a :href="`https://www.npmjs.com/package/${plugin.pkg}`" target="_blank" rel="noreferrer">
				<img :src="`https://img.shields.io/npm/dm/${plugin.pkg}?label=downloads&color=6b7280`" alt="monthly downloads" />
			</a>
		</div>
		<div class="plugin-header__chips">
			<span v-for="p in plugin.platforms" :key="p" class="chip chip--platform">{{ platformLabels[p] }}</span>
			<span v-for="f in plugin.frameworks" :key="f" class="chip chip--framework">{{ frameworkLabels[f] }}</span>
			<a class="chip chip--source" :href="`https://github.com/triniwiz/nativescript-plugins/tree/main/packages/${plugin.pkg.replace('@triniwiz/', '')}`" target="_blank" rel="noreferrer">Source</a>
		</div>
	</div>
</template>
