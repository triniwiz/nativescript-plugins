import { Color, Frame } from "@nativescript/core";
import { Configuration } from ".";
declare const TNSStripe;
export class PaymentSheet {

    static _init(context) { }

    static #getConfig(config?: Configuration): NSDictionary<string, any> {
        if (!config) {
            return NSDictionary.new();
        }
        const cfg: any = { ...config };
        if (cfg.primaryButtonColor instanceof Color) {
            cfg.primaryButtonColor = cfg.primaryButtonColor.ios;
        } else if (typeof cfg.primaryButtonColor === 'string') {
            cfg.primaryButtonColor = new Color(cfg.primaryButtonColor).ios;
        }
        return cfg;
    }

    static #handleResult(status: string, error: NSError, resolve: () => void, reject: (reason?: any) => void) {
        switch (status) {
            case 'completed':
                resolve();
                break;
            case 'canceled':
            case 'cancelled':
                reject(new Error('cancelled'));
                break;
            case 'failed':
            case 'error': {
                const err = new Error(error?.localizedDescription ?? 'failed');
                (err as any).native = error;
                reject(err);
                break;
            }
            default:
                reject(new Error(`unknown error: ${JSON.stringify(status)}`));
                break;
        }
    }

    static #presentingViewController(): UIViewController {
        const page = Frame.topmost()?.currentPage?.ios;
        return (page && this.findTopViewController(page)) || this._rootViewController;
    }

    static presentWithSetupIntent(setupIntent: string, config?: Configuration) {
        return new Promise<void>((resolve, reject) => {
            TNSStripe.presentWithSetupIntent(setupIntent, this.#getConfig(config), this.#presentingViewController(), (status, error) => {
                this.#handleResult(status, error, resolve, reject);
            });
        });
    }

    static presentWithPaymentIntent(paymentIntent: string, config?: Configuration) {
        return new Promise<void>((resolve, reject) => {
            TNSStripe.presentWithPaymentIntent(paymentIntent, this.#getConfig(config), this.#presentingViewController(), (status, error) => {
                this.#handleResult(status, error, resolve, reject);
            });
        });
    }


    private static get _rootViewController(): UIViewController | undefined {
        const keyWindow = UIApplication.sharedApplication.keyWindow;
        return keyWindow != null ? keyWindow.rootViewController : undefined;
    }

    private static findTopViewController(root: UIViewController): UIViewController | undefined {
        const presented = root.presentedViewController;
        if (presented != null) {
            return this.findTopViewController(presented);
        }
        if (root instanceof UISplitViewController) {
            const last = root.viewControllers.lastObject;
            if (last == null) {
                return root;
            }
            return this.findTopViewController(last);
        } else if (root instanceof UINavigationController) {
            const top = root.topViewController;
            if (top == null) {
                return root;
            }
            return this.findTopViewController(top);
        } else if (root instanceof UITabBarController) {
            const selected = root.selectedViewController;
            if (selected == null) {
                return root;
            }
            return this.findTopViewController(selected);
        } else {
            return root;
        }
    }
}