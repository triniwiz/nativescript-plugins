import { VideoRecorderBase, CameraPosition, CameraPositionType, Options, RecordResult, VideoFormat, VideoFormatType } from './common';
export { CameraPosition, CameraPositionType, Options, RecordResult, VideoFormat, VideoFormatType };
export declare class VideoRecorder extends VideoRecorderBase {
	options: Options;
	constructor(options?: Options);

	/** Passing `options` here is deprecated; set them on the instance instead. */
	public record(options?: Options): Promise<RecordResult>;

	public requestPermissions(explanation?: string): Promise<void>;

	public hasCameraPermission(): boolean;

	public hasAudioPermission(): boolean;

	public hasStoragePermission(): boolean;

	public requestStoragePermission(explanation?: string): Promise<void>;

	public static isAvailable(): boolean;
}
