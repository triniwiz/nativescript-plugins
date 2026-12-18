import { Color, Device, CoreTypes, Frame, Screen, Utils, View } from '@nativescript/core';
import { ToastDuration, ToastPosition, ToastyOptions } from './common';

export { ToastDuration, ToastPosition, ToastyOptions } from './common';

function toUIColor(value: Color | string): UIColor {
  return typeof value === 'string' ? new Color(value).ios : value.ios;
}

// Each Toasty keeps its own style, duration and position and hands them to Toast-Swift when shown,
// so instances don't overwrite each other through the shared ToastManager.
export class Toasty {
  private _text: string;
  private _duration: ToastDuration;
  private _durationSeconds = 2.0;
  private _position: ToastPosition;
  private _nativePosition = 2;
  private _textColor: Color | string;
  private _backgroundColor: Color | string;
  private _iOSOpts: ToastyOptions['ios'];
  private _toastStyle: ToastStyle;
  private _x: CoreTypes.LengthType | number;
  private _y: CoreTypes.LengthType | number;
  private _tapToDismiss: boolean;
  private _anchorView: any;
  private _container: UIView;

  constructor(opts?: ToastyOptions) {
    this._toastStyle = ToastStyle.new();

    this._text = opts?.text;
    this._iOSOpts = opts?.ios ?? {};
    this._x = opts?.xAxisOffset;
    this._y = opts?.yAxisOffset;
    this._tapToDismiss = opts?.tapToDismiss ?? false;
    this._anchorView = opts?.anchorView;

    this.setToastDuration(opts?.duration ?? ToastDuration.SHORT)
      .setToastPosition(opts?.position ?? ToastPosition.BOTTOM)
      .setTextColor(opts?.textColor ?? 'white')
      .setBackgroundColor(opts?.backgroundColor || 'black');

    if (this._iOSOpts.displayShadow) {
      this._toastStyle.displayShadow = true;
      if (this._iOSOpts.shadowColor) {
        this._toastStyle.shadowColor = toUIColor(this._iOSOpts.shadowColor);
      }
    }

    if (typeof this._iOSOpts.cornerRadius === 'number') {
      this._toastStyle.cornerRadius = this._iOSOpts.cornerRadius;
    }

    if (this._iOSOpts.messageNumberOfLines) {
      this._toastStyle.messageNumberOfLines = this._iOSOpts.messageNumberOfLines;
    }
  }

  get position() {
    return this._position;
  }

  set position(value: ToastPosition) {
    if (value) {
      this.setToastPosition(value);
    }
  }

  get duration() {
    return this._duration;
  }

  set duration(value: ToastDuration) {
    if (value) {
      this.setToastDuration(value);
    }
  }

  get textColor() {
    return this._textColor;
  }

  set textColor(value: Color | string) {
    if (value) {
      this.setTextColor(value);
    }
  }

  get backgroundColor() {
    return this._backgroundColor;
  }

  set backgroundColor(value: Color | string) {
    if (value) {
      this.setBackgroundColor(value);
    }
  }

  set xAxisOffset(value: CoreTypes.LengthType | number) {
    this._x = value;
  }

  set yAxisOffset(value: CoreTypes.LengthType | number) {
    this._y = value;
  }

  get xAxisOffset(): CoreTypes.LengthType | number {
    return this._x;
  }

  get yAxisOffset(): CoreTypes.LengthType | number {
    return this._y;
  }

  private static isLength(value) {
    return value && !Utils.isNullOrUndefined(value.unit) && !Utils.isNullOrUndefined(value.value);
  }

  private static toDips(value: CoreTypes.LengthType | number): number | undefined {
    if (typeof value === 'number') {
      return value;
    }
    if (Toasty.isLength(value)) {
      const length = value as CoreTypes.LengthDipUnit | CoreTypes.LengthPxUnit;
      if (length.unit === 'px') {
        return length.value / Screen.mainScreen.scale;
      }
      if (length.unit === 'dip') {
        return length.value;
      }
    }
    if (typeof value === 'string') {
      if (value.includes('px')) {
        return parseInt(value.replace('px', ''), 10) / Screen.mainScreen.scale;
      }
      if (value.includes('dip')) {
        return parseInt(value.replace('dip', ''), 10);
      }
    }
    return undefined;
  }

  private getOffset(offset: number | undefined) {
    if (offset === undefined) {
      return undefined;
    }
    let symbol: string;
    switch (this._position) {
      case ToastPosition.TOP_LEFT:
      case ToastPosition.BOTTOM_LEFT:
      case ToastPosition.CENTER_LEFT:
        symbol = '-';
        break;
      case ToastPosition.TOP_RIGHT:
      case ToastPosition.BOTTOM_RIGHT:
      case ToastPosition.CENTER_RIGHT:
        symbol = '+';
        break;
      default:
        symbol = `${offset}`.includes('-') ? '' : '-';
        break;
    }
    const result = Number(`${symbol}${offset}`);
    return Number.isNaN(result) ? undefined : result;
  }

  private _createToastView(container: UIView): UIView | null {
    try {
      return container.toastViewForMessageTitleImageStyleError(this._text, null, null, this._toastStyle);
    } catch (e) {
      return null;
    }
  }

  show() {
    if (!this._text) {
      throw new Error('Text is not set');
    }
    const container = this._getView();
    if (!container) {
      return;
    }
    const toast = this._createToastView(container);
    if (!toast) {
      return;
    }
    this._container = container;
    ToastManager.shared.isTapToDismissEnabled = this._tapToDismiss;
    container.showToastDurationPositionCompletionOffset(toast, this._durationSeconds, this._nativePosition, null, CGPointMake(this.getOffset(Toasty.toDips(this._x)) ?? 0, this.getOffset(Toasty.toDips(this._y)) ?? 0));
  }

  private _measure(): CGSize | null {
    if (!this._text) {
      return null;
    }
    try {
      const container = this._getView();
      const toast = container ? this._createToastView(container) : null;
      return toast ? toast.bounds.size : null;
    } catch (e) {
      return null;
    }
  }

  get width() {
    return this._measure()?.width ?? 0;
  }

  get height() {
    return this._measure()?.height ?? 0;
  }

  cancel() {
    const container = this._container ?? this._getView();
    container?.hideAllToastsWithIncludeActivityClearQueue(true, true);
  }

  setTextColor(value: Color | string) {
    if (value) {
      this._textColor = value;
      this._toastStyle.messageColor = toUIColor(value);
    }
    return this;
  }

  setBackgroundColor(value: Color | string) {
    if (value) {
      this._backgroundColor = value;
      this._toastStyle.backgroundColor = toUIColor(value);
    }
    return this;
  }

  setToastPosition(value: ToastPosition) {
    this._position = value;
    switch (value) {
      case ToastPosition.TOP:
        this._nativePosition = 0;
        break;
      case ToastPosition.TOP_LEFT:
        this._nativePosition = 3;
        break;
      case ToastPosition.TOP_RIGHT:
        this._nativePosition = 4;
        break;
      case ToastPosition.CENTER:
        this._nativePosition = 1;
        break;
      case ToastPosition.CENTER_LEFT:
        this._nativePosition = 5;
        break;
      case ToastPosition.CENTER_RIGHT:
        this._nativePosition = 6;
        break;
      case ToastPosition.BOTTOM_LEFT:
        this._nativePosition = 7;
        break;
      case ToastPosition.BOTTOM_RIGHT:
        this._nativePosition = 8;
        break;
      default:
        this._nativePosition = 2;
        break;
    }
    return this;
  }

  setToastDuration(value: ToastDuration) {
    this._duration = value;
    this._durationSeconds = value === ToastDuration.LONG ? 4.0 : 2.0;
    return this;
  }

  private _resolveAnchor(): UIView | null {
    const anchor = this._anchorView;
    if (!anchor) {
      return null;
    }
    if (anchor instanceof View) {
      return anchor.nativeViewProtected ?? null;
    }
    return anchor instanceof UIView ? anchor : null;
  }

  private _getView(): any {
    const anchor = this._resolveAnchor();
    if (anchor) {
      return anchor;
    }
    const frame = Frame.topmost();
    if (!frame) {
      const root = this.topViewController;
      if (!root) {
        throw new Error('There is no topmost');
      }
      return root.view.window;
    }
    let viewController = frame.viewController as UIViewController;
    if (viewController.presentedViewController) {
      // On iPad the toast stays on the presenting controller; on iPhone it shows over the modal.
      if (Device.deviceType !== CoreTypes.DeviceType.Tablet) {
        while (viewController.presentedViewController) {
          viewController = viewController.presentedViewController;
        }
      }
    }
    return viewController.view;
  }

  private static get rootViewController(): UIViewController | undefined {
    const keyWindow = UIApplication.sharedApplication.keyWindow;
    return keyWindow != null ? keyWindow.rootViewController : undefined;
  }

  private get topViewController(): UIViewController | undefined {
    const root = Toasty.rootViewController;
    if (root == null) {
      return undefined;
    }
    return this.findTopViewController(root);
  }

  private findTopViewController(root: UIViewController): UIViewController | undefined {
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
