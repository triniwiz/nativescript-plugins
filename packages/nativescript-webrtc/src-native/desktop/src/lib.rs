//! `webrtc.node` for NativeScript Linux, Windows and Xbox, on LiveKit's `libwebrtc`.

#[macro_use]
extern crate napi_derive;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;

use libwebrtc::peer_connection_factory::native::PeerConnectionFactoryExt;
use libwebrtc::peer_connection_factory::PeerConnectionFactory;

#[cfg(feature = "cpal-audio")]
mod audio_io;
mod convert;
mod data_channel;
mod events;
mod media;
mod media_devices;
mod peer_connection;
mod renderer;
mod rtp;
mod view;

static FACTORY: OnceLock<PeerConnectionFactory> = OnceLock::new();
static ZERO_PLAYOUT_DELAY: AtomicBool = AtomicBool::new(false);
static RUNTIME: OnceLock<tokio::runtime::Runtime> = OnceLock::new();

/// Some libwebrtc constructors spawn tokio tasks and panic outside a runtime.
pub(crate) fn runtime() -> &'static tokio::runtime::Runtime {
    RUNTIME.get_or_init(|| {
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .thread_name("nsc-webrtc-rt")
            .enable_all()
            .build()
            .expect("failed to start the webrtc runtime")
    })
}

pub(crate) fn new_video_source(
    resolution: libwebrtc::video_source::VideoResolution,
    is_screencast: bool,
) -> libwebrtc::video_source::native::NativeVideoSource {
    let _guard = runtime().enter();
    libwebrtc::video_source::native::NativeVideoSource::new(resolution, is_screencast)
}

pub(crate) fn factory() -> &'static PeerConnectionFactory {
    FACTORY.get_or_init(|| {
        let factory = PeerConnectionFactory::with_options(ZERO_PLAYOUT_DELAY.load(Ordering::Relaxed), false);
        // Acquiring the platform ADM stops webrtc-sys's playout pump, which cpal audio relies on.
        let use_platform_adm = !cfg!(feature = "cpal-audio") && std::env::var_os("NSC_WEBRTC_DISABLE_ADM").is_none();
        if use_platform_adm && factory.acquire_platform_adm() {
            factory.set_adm_recording_enabled(false);
            factory.set_adm_playout_enabled(true);
        }
        factory
    })
}

#[napi]
pub fn set_zero_playout_delay(enabled: bool) -> bool {
    ZERO_PLAYOUT_DELAY.store(enabled, Ordering::Relaxed);
    FACTORY.get().is_none()
}

#[napi]
pub fn version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}
