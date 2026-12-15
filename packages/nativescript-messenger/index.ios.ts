import { Frame, File, path as nsPath, knownFolders } from '@nativescript/core';
import { Attachment } from '.';

const _determineAvailability = function () {
	const isSimulator = NSProcessInfo.processInfo.environment.objectForKey('SIMULATOR_DEVICE_NAME') !== null;

	if (isSimulator) {
		console.log('SMS is not available on the Simulator');
	}

	return !isSimulator && MFMessageComposeViewController.canSendText();
};

export function available() {
	return new Promise(function (resolve, reject) {
		try {
			resolve(_determineAvailability());
		} catch (ex) {
			reject(ex);
		}
	});
}

const activeDelegates = new Set<NSObject>();

@NativeClass()
@ObjCClass(MFMessageComposeViewControllerDelegate)
class MFMessageComposeViewControllerDelegateImpl extends NSObject implements MFMessageComposeViewControllerDelegate {
	_resolve;
	_reject;
	static initWithResolveReject(resolve, reject): MFMessageComposeViewControllerDelegateImpl {
		const delegate = MFMessageComposeViewControllerDelegateImpl.new() as MFMessageComposeViewControllerDelegateImpl;
		(delegate._resolve = resolve), (delegate._reject = reject);
		return delegate;
	}
	messageComposeViewControllerDidFinishWithResult(controller: MFMessageComposeViewController, result: MessageComposeResult): void {
		controller.dismissViewControllerAnimatedCompletion(true, null);
		switch (result) {
			case MessageComposeResult.Sent:
				this._resolve({
					response: 'sent',
					message: 'Message sent.',
				});
				break;
			case MessageComposeResult.Cancelled:
				this._resolve({
					response: 'cancelled',
					message: 'User cancelled the message.',
				});
				break;
			case MessageComposeResult.Failed:
				this._reject(new Error('Unable to send text message.'));
				break;
		}
		activeDelegates.delete(this);
	}
}

function getIdentifier(value) {
	switch (value) {
		case 'image/jpg':
		case 'image/jpeg':
			return kUTTypeJPEG;
		case 'image/gif':
			return kUTTypeGIF;
		case 'image/png':
			return kUTTypePNG;
		case 'video/mp4':
			return kUTTypeMPEG4;
		default:
			return 'public.data';
	}
}

export function send(numbers?: Array<string>, message?: string, subject?: string, media?: Array<Attachment>) {
	return new Promise((resolve, reject) => {
		if (!MFMessageComposeViewController.canSendText()) {
			reject("You're not able to send SMS messages. Please check device settings.");
			return;
		}

		const ctrl = MFMessageComposeViewController.new();

		if (Array.isArray(numbers)) {
			ctrl.recipients = numbers as any;
		}

		if (message) {
			ctrl.body = message;
		}

		if (subject && MFMessageComposeViewController.canSendSubject()) {
			ctrl.subject = subject;
		}

		if (Array.isArray(media) && media.length) {
			if (!MFMessageComposeViewController.canSendAttachments()) {
				reject("You're not able to send MMS messages. Please check device settings.");
				return;
			}

			for (const attachment of media) {
				const filePath = attachment?.path;
				if (!filePath) {
					reject('File has no path! ');
					return;
				}
				const data = _getDataForAttachmentPath(filePath);
				if (data == null) {
					reject('File not found for path: ' + filePath);
					return;
				}
				const fileName = attachment.fileName || filePath.substring(filePath.lastIndexOf('/') + 1);
				if (!ctrl.addAttachmentDataTypeIdentifierFilename(data, getIdentifier(attachment.mimeType), fileName)) {
					reject('Unable to attach file: ' + filePath);
					return;
				}
			}
		}

		const delegate = MFMessageComposeViewControllerDelegateImpl.initWithResolveReject(resolve, reject);
		ctrl.messageComposeDelegate = delegate;

		const page = Frame.topmost()?.currentPage;
		const rootVC = (page?.ios && findTopViewController(page.ios)) || findTopViewController(_rootViewController());
		if (!rootVC) {
			reject('Unable to present the message composer.');
			return;
		}

		activeDelegates.add(delegate);
		rootVC.presentViewControllerAnimatedCompletion(ctrl, true, null);
	});
}

function _rootViewController(): UIViewController | undefined {
	const keyWindow = UIApplication.sharedApplication.keyWindow;
	return keyWindow != null ? keyWindow.rootViewController : undefined;
}

function findTopViewController(root: UIViewController): UIViewController | undefined {
	if (!root) {
		return undefined;
	}
	const presented = root.presentedViewController;
	if (presented != null) {
		return findTopViewController(presented);
	}
	if (root instanceof UISplitViewController) {
		const last = root.viewControllers.lastObject;
		if (last == null) {
			return root;
		}
		return findTopViewController(last);
	} else if (root instanceof UINavigationController) {
		const top = root.topViewController;
		if (top == null) {
			return root;
		}
		return findTopViewController(top);
	} else if (root instanceof UITabBarController) {
		const selected = root.selectedViewController;
		if (selected == null) {
			return root;
		}
		return findTopViewController(selected);
	} else {
		return root;
	}
}

function _getDataForAttachmentPath(path) {
	var data = null;
	if (path.startsWith('~/')) {
		path = nsPath.join(knownFolders.currentApp().path, path.replace('~', ''));
	}
	if (path.indexOf('file:///') === 0) {
		data = _dataForAbsolutePath(path);
	} else if (path.indexOf('file://') === 0) {
		data = _dataForAsset(path);
	} else if (path.indexOf('base64:') === 0) {
		data = _dataFromBase64(path);
	} else {
		const fileManager = NSFileManager.defaultManager;
		if (fileManager.fileExistsAtPath(path)) {
			data = fileManager.contentsAtPath(path);
		}
	}
	return data;
}

function _dataFromBase64(base64String) {
	base64String = base64String.substring(base64String.indexOf('://') + 3);
	return NSData.alloc().initWithBase64EncodedStringOptions(base64String, NSDataBase64DecodingOptions.IgnoreUnknownCharacters);
}

function _dataForAsset(path) {
	path = path.replace('file://', '/');

	if (!File.exists(path)) {
		console.log('File does not exist: ' + path);
		return null;
	}

	const localFile = File.fromPath(path);
	return localFile.readSync(function (e) {
		console.log('read file error:', e);
	});
}

function _dataForAbsolutePath(path) {
	var fileManager = NSFileManager.defaultManager;
	var absPath = path.replace('file://', '');

	if (!fileManager.fileExistsAtPath(absPath)) {
		return null;
	}

	return fileManager.contentsAtPath(absPath);
}
