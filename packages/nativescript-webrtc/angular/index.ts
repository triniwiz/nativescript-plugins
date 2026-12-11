import { Directive, NgModule, NO_ERRORS_SCHEMA } from '@angular/core';
import { registerElement } from '@nativescript/angular';
import { WebRTCView } from '@triniwiz/nativescript-webrtc';

registerElement('WebRTCView', () => WebRTCView);

@Directive({
	selector: 'WebRTCView',
	standalone: false,
})
export class WebRTCViewDirective {}

export const WEBRTC_DIRECTIVES = [WebRTCViewDirective];

@NgModule({
	declarations: [WEBRTC_DIRECTIVES],
	exports: [WEBRTC_DIRECTIVES],
	schemas: [NO_ERRORS_SCHEMA],
})
export class WebRTCModule {}
