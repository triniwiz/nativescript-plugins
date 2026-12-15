import { defineConfig } from 'vitepress';
import { categories, plugins } from './plugins';

const base = '/nativescript-plugins/';

const pluginSidebar = [
	{
		text: 'Plugins',
		items: [{ text: 'All plugins', link: '/api-reference/' }],
	},
	...categories.map((category) => ({
		text: category,
		collapsed: false,
		items: plugins.filter((p) => p.category === category).map((p) => ({ text: p.title, link: `/api-reference/${p.slug}` })),
	})),
];

export default defineConfig({
	base,
	title: 'triniwiz plugins',
	titleTemplate: ':title · NativeScript plugins by triniwiz',
	description: 'Documentation for the @triniwiz NativeScript plugins.',
	lang: 'en-US',
	lastUpdated: true,
	cleanUrls: false,
	head: [
		['link', { rel: 'icon', type: 'image/svg+xml', href: `${base}logo.svg` }],
		['meta', { name: 'theme-color', content: '#3b6cff' }],
		['meta', { property: 'og:type', content: 'website' }],
		['meta', { property: 'og:title', content: 'NativeScript plugins by triniwiz' }],
		['meta', { property: 'og:description', content: 'Documentation for the @triniwiz NativeScript plugins.' }],
	],
	markdown: {
		theme: { light: 'github-light', dark: 'github-dark' },
	},
	themeConfig: {
		logo: '/logo.svg',
		siteTitle: 'triniwiz plugins',
		nav: [
			{ text: 'Guide', link: '/guide/getting-started', activeMatch: '/guide/' },
			{ text: 'Plugins', link: '/api-reference/', activeMatch: '/api-reference/' },
			{
				text: 'Links',
				items: [
					{ text: 'NativeScript', link: 'https://nativescript.org' },
					{ text: 'npm', link: 'https://www.npmjs.com/~triniwiz' },
					{ text: 'Sponsor', link: 'https://github.com/sponsors/triniwiz' },
				],
			},
		],
		sidebar: {
			'/guide/': [
				{
					text: 'Guide',
					items: [
						{ text: 'Getting started', link: '/guide/getting-started' },
						{ text: 'Using with frameworks', link: '/guide/frameworks' },
						{ text: 'Troubleshooting', link: '/guide/troubleshooting' },
						{ text: 'Contributing', link: '/guide/contributing' },
					],
				},
				...pluginSidebar,
			],
			'/api-reference/': pluginSidebar,
		},
		socialLinks: [{ icon: 'github', link: 'https://github.com/triniwiz/nativescript-plugins' }],
		editLink: {
			pattern: 'https://github.com/triniwiz/nativescript-plugins/edit/main/docs/src/:path',
			text: 'Edit this page on GitHub',
		},
		search: { provider: 'local' },
		outline: { level: [2, 3] },
		footer: {
			message: 'Released under the Apache 2.0 License.',
			copyright: 'Copyright © Osei Fortune',
		},
	},
});
