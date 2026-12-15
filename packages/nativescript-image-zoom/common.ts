import {ImageAsset, ImageSource, Property, View, CoreTypes} from "@nativescript/core";

export class ImageZoomBase extends View {
  src: string | ImageSource | ImageAsset;
  zoomScale: number;
  minZoom: number;
  maxZoom: number;
  stretch: string;
  resize: string;
}

export const resizeProperty = new Property<ImageZoomBase, string>({
  name: 'resize'
});

export const stretchProperty = new Property<ImageZoomBase, CoreTypes.ImageStretchType>({
  name: 'stretch'
});

const numberConverter = (value: string) => parseFloat(value);

export const zoomScaleProperty = new Property<ImageZoomBase, number>({
  name: 'zoomScale',
  defaultValue: 1,
  valueConverter: numberConverter
});

export const minZoomScaleProperty = new Property<ImageZoomBase, number>({
  name: 'minZoom',
  defaultValue: 1,
  valueConverter: numberConverter
});

export const maxZoomScaleProperty = new Property<ImageZoomBase, number>({
  name: 'maxZoom',
  defaultValue: 4,
  valueConverter: numberConverter
});

export const srcProperty = new Property<ImageZoomBase, any>({
  name: 'src'
});

srcProperty.register(ImageZoomBase);
stretchProperty.register(ImageZoomBase);
zoomScaleProperty.register(ImageZoomBase);
minZoomScaleProperty.register(ImageZoomBase);
maxZoomScaleProperty.register(ImageZoomBase);
resizeProperty.register(ImageZoomBase);
