export type Platform = 'ios' | 'android' | 'windows' | 'xbox' | 'linux';
export type Framework = 'core' | 'angular' | 'vue' | 'react' | 'svelte';

export interface PluginInfo {
	slug: string;
	title: string;
	pkg: string;
	description: string;
	category: Category;
	platforms: Platform[];
	frameworks: Framework[];
}

export const categories = ['UI & Layout', 'Media & Communication', 'Networking & Realtime', 'Data & Backend', 'Payments, Auth & Engagement', 'Device'] as const;

export type Category = (typeof categories)[number];

const mobile: Platform[] = ['ios', 'android'];
const core: Framework[] = ['core'];
const all: Framework[] = ['core', 'angular', 'vue', 'react', 'svelte'];

export const plugins: PluginInfo[] = [
	{ slug: 'accordion', title: 'Accordion', pkg: '@triniwiz/nativescript-accordion', description: 'Expandable and collapsible sections backed by native list views.', category: 'UI & Layout', platforms: mobile, frameworks: ['core', 'angular', 'vue'] },
	{ slug: 'image-cache-it', title: 'Image Cache It', pkg: '@triniwiz/nativescript-image-cache-it', description: 'Cached remote images with placeholders, transitions and filters.', category: 'UI & Layout', platforms: mobile, frameworks: ['core', 'angular', 'vue'] },
	{ slug: 'image-zoom', title: 'Image Zoom', pkg: '@triniwiz/nativescript-image-zoom', description: 'Pinch-to-zoom image view.', category: 'UI & Layout', platforms: mobile, frameworks: core },
	{ slug: 'markdown', title: 'Markdown', pkg: '@triniwiz/nativescript-markdown', description: 'Streaming markdown rendering and a markdown editor for chat-style apps.', category: 'UI & Layout', platforms: ['ios', 'android', 'windows', 'linux'], frameworks: core },
	{ slug: 'nested-scrollview', title: 'Nested ScrollView', pkg: '@triniwiz/nativescript-nested-scrollview', description: 'A ScrollView that plays nicely with nested scrolling children.', category: 'UI & Layout', platforms: mobile, frameworks: core },
	{ slug: 'pager', title: 'Pager', pkg: '@triniwiz/nativescript-pager', description: 'Carousel / pager with templates, indicators, peeking, circular mode and autoplay.', category: 'UI & Layout', platforms: mobile, frameworks: all },
	{ slug: 'pdf', title: 'PDF', pkg: '@triniwiz/nativescript-pdf', description: 'Display PDF documents and create new ones.', category: 'UI & Layout', platforms: ['ios', 'android', 'windows', 'linux'], frameworks: core },
	{ slug: 'popup', title: 'Popup', pkg: '@triniwiz/nativescript-popup', description: 'Anchored popups that host any NativeScript view.', category: 'UI & Layout', platforms: mobile, frameworks: core },
	{ slug: 'star-ratings', title: 'Star Ratings', pkg: '@triniwiz/nativescript-star-ratings', description: 'Star rating view.', category: 'UI & Layout', platforms: mobile, frameworks: core },
	{ slug: 'toasty', title: 'Toasty', pkg: '@triniwiz/nativescript-toasty', description: 'Customizable toast messages.', category: 'UI & Layout', platforms: mobile, frameworks: core },
	{ slug: 'tooltip', title: 'Tooltip', pkg: '@triniwiz/nativescript-tooltip', description: 'Tooltips anchored to any view.', category: 'UI & Layout', platforms: mobile, frameworks: core },
	{ slug: 'yogalayout', title: 'Yoga Layout', pkg: '@triniwiz/nativescript-yogalayout', description: 'Flexbox layout powered by Yoga.', category: 'UI & Layout', platforms: mobile, frameworks: all },
	{ slug: 'youtube-player', title: 'YouTube Player', pkg: '@triniwiz/nativescript-youtubeplayer', description: 'Embedded YouTube player.', category: 'UI & Layout', platforms: mobile, frameworks: all },

	{ slug: 'webrtc', title: 'WebRTC', pkg: '@triniwiz/nativescript-webrtc', description: 'The browser WebRTC API: RTCPeerConnection, RTCDataChannel, getUserMedia and more.', category: 'Media & Communication', platforms: ['ios', 'android', 'windows', 'xbox', 'linux'], frameworks: ['core', 'angular', 'vue'] },
	{ slug: 'opentok', title: 'OpenTok', pkg: '@triniwiz/nativescript-opentok', description: 'Vonage Video (OpenTok) sessions, publishers and subscribers.', category: 'Media & Communication', platforms: mobile, frameworks: core },
	{ slug: 'ffmpeg', title: 'FFmpeg', pkg: '@triniwiz/nativescript-ffmpeg', description: 'Run FFmpeg and FFprobe commands.', category: 'Media & Communication', platforms: mobile, frameworks: core },
	{ slug: 'video-recorder', title: 'Video Recorder', pkg: '@triniwiz/nativescript-videorecorder', description: 'Record video with the native camera UI.', category: 'Media & Communication', platforms: mobile, frameworks: core },
	{ slug: 'messenger', title: 'Messenger', pkg: '@triniwiz/nativescript-messenger', description: 'Compose SMS messages.', category: 'Media & Communication', platforms: mobile, frameworks: core },

	{ slug: 'socketio', title: 'Socket.IO', pkg: '@triniwiz/nativescript-socketio', description: 'Native Socket.IO client.', category: 'Networking & Realtime', platforms: mobile, frameworks: ['core', 'angular'] },
	{ slug: 'sse', title: 'Server-Sent Events', pkg: '@triniwiz/nativescript-sse', description: 'Server-Sent Events client.', category: 'Networking & Realtime', platforms: mobile, frameworks: core },
	{ slug: 'pusher-channels', title: 'Pusher Channels', pkg: '@triniwiz/nativescript-pusher-channels', description: 'Pusher Channels client.', category: 'Networking & Realtime', platforms: mobile, frameworks: core },
	{ slug: 'downloader', title: 'Downloader', pkg: '@triniwiz/nativescript-downloader', description: 'File downloads with progress, pause and resume.', category: 'Networking & Realtime', platforms: mobile, frameworks: core },

	{ slug: 'couchbase', title: 'Couchbase Lite', pkg: '@triniwiz/nativescript-couchbase', description: 'Couchbase Lite database with queries and replication.', category: 'Data & Backend', platforms: ['ios', 'android', 'windows', 'linux'], frameworks: core },

	{ slug: 'stripe', title: 'Stripe', pkg: '@triniwiz/nativescript-stripe', description: 'Stripe payments: PaymentSheet, card fields, Apple Pay and Google Pay.', category: 'Payments, Auth & Engagement', platforms: mobile, frameworks: all },
	{ slug: 'descope', title: 'Descope', pkg: '@triniwiz/nativescript-descope', description: 'Descope authentication flows and sessions.', category: 'Payments, Auth & Engagement', platforms: mobile, frameworks: core },
	{ slug: 'klaviyo-sdk', title: 'Klaviyo', pkg: '@triniwiz/nativescript-klaviyo-sdk', description: 'Klaviyo profiles, events and in-app forms.', category: 'Payments, Auth & Engagement', platforms: mobile, frameworks: core },
	{ slug: 'klaviyo-push-sdk', title: 'Klaviyo Push', pkg: '@triniwiz/nativescript-klaviyo-push-sdk', description: 'Klaviyo push notifications.', category: 'Payments, Auth & Engagement', platforms: mobile, frameworks: core },

	{ slug: 'accelerometer', title: 'Accelerometer', pkg: '@triniwiz/nativescript-accelerometer', description: 'Accelerometer readings.', category: 'Device', platforms: mobile, frameworks: core },
];

export const inDevelopment: { name: string; pkg: string }[] = [
	{ name: 'Appwrite', pkg: '@triniwiz/nativescript-appwrite' },
	{ name: 'Autocomplete', pkg: '@triniwiz/nativescript-autocomplete' },
	{ name: 'AWS SDK', pkg: '@triniwiz/nativescript-aws-sdk' },
	{ name: 'AWS SDK S3', pkg: '@triniwiz/nativescript-aws-sdk-s3' },
	{ name: 'HERE', pkg: '@triniwiz/nativescript-here' },
	{ name: 'Image Optimize', pkg: '@triniwiz/nativescript-imageoptimize' },
	{ name: 'Parse SDK', pkg: '@triniwiz/nativescript-parsesdk' },
	{ name: 'PubNub', pkg: '@triniwiz/nativescript-pubnub' },
	{ name: 'Pusher Beams', pkg: '@triniwiz/nativescript-pusher-beams' },
	{ name: 'Radar', pkg: '@triniwiz/nativescript-radar-io' },
	{ name: 'Sinch', pkg: '@triniwiz/nativescript-sinch' },
	{ name: 'Splash Screen', pkg: '@triniwiz/nativescript-splashscreen' },
	{ name: 'Text Drawable', pkg: '@triniwiz/nativescript-textdrawable' },
	{ name: 'Twitter', pkg: '@triniwiz/nativescript-twitter' },
	{ name: 'Video Editor', pkg: '@triniwiz/nativescript-video-editor' },
];

export const pluginBySlug = (slug: string) => plugins.find((p) => p.slug === slug);
