<script setup lang="ts">
import { computed, ref } from 'vue';
import { withBase } from 'vitepress';
import { categories, plugins } from '../../plugins';

const query = ref('');

const groups = computed(() => {
	const q = query.value.trim().toLowerCase();
	const matches = q ? plugins.filter((p) => `${p.title} ${p.pkg} ${p.description}`.toLowerCase().includes(q)) : plugins;
	return categories.map((category) => ({ category, items: matches.filter((p) => p.category === category) })).filter((g) => g.items.length);
});
</script>

<template>
	<div class="plugin-grid">
		<input v-model="query" class="plugin-grid__search" type="search" placeholder="Filter plugins…" aria-label="Filter plugins" />
		<section v-for="group in groups" :key="group.category" class="plugin-grid__group">
			<h2 :id="group.category.toLowerCase().replace(/[^a-z]+/g, '-')">{{ group.category }}</h2>
			<div class="plugin-grid__items">
				<a v-for="p in group.items" :key="p.slug" class="plugin-card" :href="withBase(`/api-reference/${p.slug}.html`)">
					<span class="plugin-card__title">{{ p.title }}</span>
					<span class="plugin-card__pkg">{{ p.pkg }}</span>
					<span class="plugin-card__description">{{ p.description }}</span>
					<span class="plugin-card__chips">
						<span v-for="pl in p.platforms" :key="pl" class="chip chip--platform">{{ pl }}</span>
					</span>
				</a>
			</div>
		</section>
		<p v-if="!groups.length" class="plugin-grid__empty">No plugins match “{{ query }}”.</p>
	</div>
</template>
