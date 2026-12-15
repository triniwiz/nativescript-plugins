import { Observable } from '@nativescript/core';

export class SSE {
  readonly events: Event & Observable;

  constructor(url: string, headers?: Record<string, string>);

  addEventListener(event: 'open', handler: (data: OpenEventData) => void): void;
  addEventListener(event: 'error', handler: (data: ErrorEventData) => void): void;
  addEventListener(event: 'close', handler: (data: CloseEventData) => void): void;
  addEventListener(event: string, handler: (data: MessageEventData) => void): void;

  removeEventListener(event: string, handler: (data: any) => void): void;

  connect(): void;

  close(): void;
}

export interface MessageEventData {
  event: string;
  message: {
    data: string;
    lastEventId: string;
    /** Android only. */
    origin?: string;
  };
}

export interface OpenEventData {
  connected: boolean;
}

export interface ErrorEventData {
  error: string;
}

export interface CloseEventData {
  willReconnect: boolean;
}

interface Event {
  on(event: 'onMessage', callback: (data: MessageData) => void): void;

  on(event: 'onError', callback: (error: MessageError) => void): void;

  on(event: 'onConnect', callback: (data: MessageConnected) => void): void;

  on(event: 'onComment', callback: (data: MessageComment) => void): void;

  on(event: 'willReconnect', callback: (data: MessageWillReconnect) => void): void;
}

export interface MessageData {
  object: MessageEventData;
}

export interface MessageError {
  object: ErrorEventData;
}

export interface MessageConnected {
  object: OpenEventData;
}

export interface MessageComment {
  object: {
    comment: string;
  };
}

export interface MessageWillReconnect {
  object: CloseEventData;
}
