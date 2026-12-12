declare const Windows: any;

function request(name: 'webcam' | 'microphone'): Promise<void> {
  try {
    const { AppCapability, AppCapabilityAccessStatus } = Windows.Security.Authorization.AppCapabilityAccess;
    const capability = AppCapability.Create(name);
    if (capability.CheckAccess() !== AppCapabilityAccessStatus.UserPromptRequired) {
      return Promise.resolve();
    }
    return Promise.resolve(capability.RequestAccessAsync()).then(
      () => undefined,
      () => undefined,
    );
  } catch {
    return Promise.resolve();
  }
}

// Media Foundation fails with access denied while the user hasn't decided yet, without asking: show
// Windows' consent prompt first.
export function requestCaptureAccess(audio: boolean, video: boolean): Promise<void> {
  return (video ? request('webcam') : Promise.resolve()).then(() => (audio ? request('microphone') : undefined));
}
