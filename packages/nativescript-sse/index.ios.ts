import {BaseSSE} from './common';
import {fromObject} from '@nativescript/core';

declare const WeakRef, EventSource;

export class SSE extends BaseSSE {
  private readonly _headers: NSDictionary<any, any>;
  private readonly _url: NSURL;
  private readonly _es: any;
  private lastEventId: string;
  private _eventListeners: any;
  private _closed = false;
  private _reconnectTimer: any;

  constructor(url: string, headers: any = {}) {
    super(url, headers);
    this._eventListeners = {};
    this._url = NSURL.alloc().initWithString(url);
    this._headers = NSDictionary.alloc().initWithDictionary(headers);
    this._es = EventSource.alloc().initWithUrlHeaders(this._url, this._headers);
    const ref = new WeakRef(this);
    const owner = ref.get();
    this._es.onMessage((id, event, data) => {
      this.lastEventId = id;
      const eventObject = {
        event,
        message: {data: data, lastEventId: id}
      };
      owner.events.notify({
        eventName: 'onMessage',
        object: fromObject(eventObject)
      });
      this._eventListeners.message?.forEach((handler) => {
        handler(eventObject);
      })
    });
    this._es.onComplete((statusCode, shouldReconnect, err) => {
      if (err && !this._closed) {
        owner.events.notify({
          eventName: 'onError',
          object: fromObject({
            error: err.localizedDescription
          })
        });
      }
      if (err && !this._closed) {
        this._eventListeners.error?.forEach((handler) => {
          handler({error: err.localizedDescription});
        });
      }
      this._eventListeners.close?.forEach((handler) => {
        handler({willReconnect: !this._closed});
      });

      if (this._closed) {
        return;
      }
      owner.events.notify({
        eventName: 'willReconnect',
        object: fromObject({willReconnect: true})
      });
      // Reconnects regardless of shouldReconnect to match Android.
      this._reconnectTimer = setTimeout(() => {
        this._reconnectTimer = undefined;
        if (!this._closed) {
          this._es.connectWithLastEventId(this.lastEventId ?? "");
        }
      }, 2000);
    });
    this._es.onOpen(() => {
      const eventObject = {
        connected: true
      };
      owner.events.notify({
        eventName: 'onConnect',
        object: fromObject(eventObject)
      });
      this._eventListeners.open?.forEach((handler) => {
        handler(eventObject);
      });
    });
    this.connect();
  }

  public addEventListener(event: string, handler: any): void {
    if (!this._es) return;
    const ref = new WeakRef(this);
    const owner = ref.get();
    const eventTypes = ['open', 'close', 'error', 'message'];
    if (!eventTypes.includes(event)) {
      this._es.addEventListenerHandler(event, (id, event, data) => {
        const eventObject = {
          event,
          message: {data: data, lastEventId: id}
        };
        owner.events.notify({
          eventName: 'onMessage',
          object: fromObject(eventObject)
        });
        this._eventListeners[event]?.forEach((handler) => {
          handler(eventObject);
        })
      });
    }
    if (this._eventListeners[event] === undefined) {
      this._eventListeners[event] = [];
    }
    this._eventListeners[event].push(handler);
  }

  public removeEventListener(event: string, handler: any): void {
    if (!this._es) return;
    if (this._eventListeners[event] !== undefined) {
      this._eventListeners[event] = this._eventListeners[event].filter(h => h !== handler);
    }
    if (!this._eventListeners[event] || this._eventListeners[event].length === 0) {
      this._es.removeEventListener(event);
    }
  }

  public connect(): void {
    if (!this._es) return;
    this._closed = false;
    this._es.connectWithLastEventId(this.lastEventId ?? "");
  }

  public close(): void {
    if (!this._es) return;
    this._closed = true;
    if (this._reconnectTimer !== undefined) {
      clearTimeout(this._reconnectTimer);
      this._reconnectTimer = undefined;
    }
    this._es.disconnect();
  }
}
