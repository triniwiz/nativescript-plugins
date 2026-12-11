export default {
	install(Vue) {
		Vue.registerElement('WebRTCView', () => require('../').WebRTCView);
	},
};
