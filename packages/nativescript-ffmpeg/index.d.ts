export * from './common';
import { TNSSessionBase, TNSLogBase, TNSStatisticsBase, TNSMediaStreamBase, TNSMediaInformationBase, TNSReturnCodeBase, TNSLogRedirectionStrategy, TNSSessionState, LogLevel } from './common';
export declare class TNSSession extends TNSSessionBase {
	readonly android;
	readonly ios: any;

	cancel(): void;

	addLog(log: TNSLogBase): void;

	readonly allLogs: TNSLogBase[];

	readonly allLogsAsString: string;

	allLogsAsStringWithTimeout(waitTimeout: number): string;

	allLogsWithTimeout(waitTimeout: number): any[];

	readonly arguments: string[];

	readonly command: string;

	readonly createTime: Date;

	readonly duration: number;

	readonly endTime: Date;

	readonly failStackTrace: string;

	readonly logRedirectionStrategy: TNSLogRedirectionStrategy;

	readonly logs: TNSLogBase[];

	readonly logsAsString: string;

	readonly output: string;

	readonly returnCode: TNSReturnCodeBase;

	readonly sessionId: number;

	readonly startTime: Date;

	readonly isFFmpeg: boolean;

	readonly isFFprobe: boolean;

	startRunning(): void;

	readonly thereAreAsynchronousMessagesInTransmit: boolean;

	readonly state: TNSSessionState;
}

export declare class TNSLog extends TNSLogBase {
	readonly android: any;
	readonly ios: any;
	readonly sessionId: number;
	readonly logLevel: LogLevel;
	readonly message: string;
}

export declare class TNSStatistics extends TNSStatisticsBase {
	readonly ios: any;
	readonly android: any;
	readonly bitrate: number;
	readonly sessionId: number;
	readonly size: number;
	readonly speed: number;
	readonly time: number;
	readonly videoFps: number;
	readonly videoFrameNumber: number;
	readonly videoQuality: number;
}

export declare class TNSReturnCode extends TNSReturnCodeBase {
	readonly ios: any;
	readonly android: any;
	readonly isSuccess: boolean;
	readonly isCancel: boolean;
	readonly isError: boolean;
	readonly value: number;
}

export declare class TNSMediaStream extends TNSMediaStreamBase {
	readonly ios: any;
	readonly android: any;

	readonly id: number;
	readonly type: string;
	readonly codec: string;
	readonly fullCodec: string;
	readonly format: string;
	readonly width: number;
	readonly height: number;
	readonly bitrate: string;
	readonly sampleRate: string;
	readonly sampleFormat: string;
	readonly channelLayout: string;
	readonly sampleAspectRatio: string;
	readonly displayAspectRatio: string;
	readonly averageFrameRate: string;
	readonly realFrameRate: string;
	readonly timeBase: string;
	readonly codecTimeBase: string;
}

export declare class TNSMediaInformation extends TNSMediaInformationBase {
	readonly ios: any;
	readonly android: any;
	readonly bitrate: string;
	readonly duration: string;
	readonly format: string;
	readonly fileName: string;
	readonly startTime: string;
	readonly tags: { [key: string]: any };
	readonly streams: TNSMediaStream[];
}

export declare class FFmpeg {
	public static execute(cmd: string, statisticsCallback?: (statistics: TNSStatistics) => void, logCallback?: (log: TNSLog) => void): Promise<TNSSession>;

	public static executeWithArguments(args: string[], statisticsCallback?: (statistics: TNSStatistics) => void, logCallback?: (log: TNSLog) => void): Promise<TNSSession>;

	public static getFFmpegVersion(): string;

	public static getPlatform(): string;

	public static cancel(): void;

	public static getMediaInformation(file: string, sessionCallback?: (session: TNSSession) => void, logCallback?: (log: TNSLog) => void, timeOut?: number): Promise<TNSMediaInformation>;

	public static disableRedirection(): void;

	public static enableRedirection(): void;

	public static getLogLevel(): LogLevel;

	public static setLogLevel(level: LogLevel): void;

	public static disableLogs(): void;

	public static disableStatistics(): void;

	public static enableLogCallback(callback?: (log: TNSLog) => void): void;

	public static enableStatisticsCallback(callback?: (statistics: TNSStatistics) => void): void;

	public static resetStatistics(): void;

	public static getExternalLibraries(): string[];

	public static getLastReceivedStatistics(): TNSStatistics | undefined;

	public static getLastReturnCode(): TNSReturnCode | undefined;

	public static getLastCommandOutput(): string;

	public static setFontDirectory(path: string, mapping?: Record<string, string>): void;

	public static setFontconfigConfigurationPath(path: string): number;
}
