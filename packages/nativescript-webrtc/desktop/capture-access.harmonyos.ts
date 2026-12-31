import { host, load } from 'ns:arkts';

export async function requestCaptureAccess(audio: boolean, video: boolean): Promise<void> {
	const { createAtManager } = load('@ohos.abilityAccessCtrl');
	const permissions = [audio && 'ohos.permission.MICROPHONE', video && 'ohos.permission.CAMERA'].filter(Boolean);
	const { authResults } = await createAtManager().requestPermissionsFromUser(host.context, permissions);
	if (Array.from(authResults).some((result) => result !== 0)) {
		const error = new Error('Permission denied');
		error.name = 'NotAllowedError';
		throw error;
	}
}
