import {Observable} from '@nativescript/core';

export abstract class DownloaderBase extends Observable {
  downloadsData: Map<String, any>;
  /**
   * Native android instance
   */
  android: any;

  /**
   * Native ios instance of [AFURLSessionManager](http://cocoadocs.org/docsets/AFNetworking/3.1.0/Classes/AFURLSessionManager.html)
   */
  ios: any;

  constructor() {
    super();
  }

  public abstract createDownload(options: DownloadOptions): string;

  public abstract start(
    id: string,
    progress?: Function
  ): Promise<DownloadEventData>;

  public abstract resume(id: string): void;

  public abstract pause(id: string): void;

  public abstract cancel(id: string): void;

  public abstract getStatus(id: string): StatusCode;

  public abstract getPath(id: string): string;
}

export function generateId(): string {
  if (global.isIOS) {
    return NSUUID.UUID().UUIDString
  }
  if (global.isAndroid) {
    return java.util.UUID.randomUUID().toString();
  }
  return 'xxxxxxxx-xxxx-xxxx-yxxx-xxxxxxxxxxxx'.replace(/[xy]/g, function (c) {
    const r = (Math.random() * 16) | 0,
      v = c === 'x' ? r : (r & 0x3) | 0x8;
    return v.toString(16);
  });
}

export function buildUrl(url: string, query?: Object | string): string {
  if (!query) {
    return url;
  }
  let queryString = '';
  if (typeof query === 'object') {
    const keys = Object.keys(query);
    const parts = [];
    for (const key of keys) {
      const value = query[key];
      if (value === undefined) {
        continue;
      }
      parts.push(encodeURIComponent(key) + '=' + encodeURIComponent(value === null ? '' : value));
    }
    queryString = parts.join('&');
  } else if (typeof query === 'string') {
    const first = query.charAt(0);
    queryString = encodeURI(first === '?' || first === '&' ? query.substring(1) : query);
  }
  if (!queryString) {
    return url;
  }
  const index = url.indexOf('?');
  if (index === -1) {
    return url + '?' + queryString;
  }
  const last = url.charAt(url.length - 1);
  return url + (last === '?' || last === '&' ? '' : '&') + queryString;
}

export interface DownloadEventError {
  status: string;
  message: string;
  native: any;
}

export interface DownloadEventData {
  status: string;
  path: string;
  message?: string;
}

export interface ProgressEventData {
  value: number;
  currentSize: number;
  totalSize: number;
  speed: number;
}

export enum StatusCode {
  PENDING = 'pending',
  PAUSED = 'paused',
  DOWNLOADING = 'downloading',
  COMPLETED = 'completed',
  ERROR = 'error'
}

export interface DownloadOptions {
  url: string;
  query?: Object | string;
  headers?: Record<string, string>;
  path?: string;
  fileName?: string;
}


export interface DownloadsData {
  status?: StatusCode;
  resolve?: Function;
  reject?: Function;
  callback?: Function;
  request?: any;
  path?: string;
}
