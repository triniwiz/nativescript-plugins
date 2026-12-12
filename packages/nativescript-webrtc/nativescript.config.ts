import { NativeScriptConfig } from '@nativescript/core';

export default {
	ios: {
		SPMPackages: [
			{
				name: 'WebRTC',
				libs: ['WebRTC'],
				repositoryURL: 'https://github.com/webrtc-sdk/Specs',
				version: '150.7871.09',
			},
		],
	},
} as NativeScriptConfig;
