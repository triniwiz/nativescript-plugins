import { knownFolders, path } from '@nativescript/core';

export function documentsPath(): string {
	return knownFolders.documents().path;
}

export function appPath(): string {
	return knownFolders.currentApp().path;
}

export function joinPath(...parts: string[]): string {
	return path.join(...parts);
}
