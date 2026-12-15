import {
  DownloaderBase,
  DownloadEventData,
  DownloadOptions,
  ProgressEventData,
  StatusCode
} from './common';

export {
  DownloadEventData,
  DownloadOptions,
  StatusCode,
  DownloadEventError,
  ProgressEventData
} from './common';

export declare class Downloader extends DownloaderBase {

  static setTimeout(timeout: number): void;

  createDownload(options: DownloadOptions): string;

  getStatus(id: string): StatusCode;

  start(id: string, progress?: (data: ProgressEventData) => void): Promise<DownloadEventData>;

  resume(id: string): void;

  cancel(id: string): void;

  pause(id: string): void;

  getPath(id: string): string | null;
}
