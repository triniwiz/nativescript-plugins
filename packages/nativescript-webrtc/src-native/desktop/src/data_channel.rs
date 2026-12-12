use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use libwebrtc::data_channel::{DataChannel, DataChannelInit, DataChannelState};
use napi::bindgen_prelude::*;

use crate::convert::{data_channel_state, dom_error};
use crate::events::{EventSink, EventValue, JsEvent};

#[napi(object)]
#[derive(Default)]
pub struct DataChannelInitJs {
    pub ordered: Option<bool>,
    pub max_packet_life_time: Option<i32>,
    pub max_retransmits: Option<i32>,
    pub protocol: Option<String>,
    pub negotiated: Option<bool>,
    pub id: Option<i32>,
}

impl From<DataChannelInitJs> for DataChannelInit {
    fn from(js: DataChannelInitJs) -> Self {
        let mut init = DataChannelInit::default();
        if let Some(v) = js.ordered {
            init.ordered = v;
        }
        init.max_retransmit_time = js.max_packet_life_time;
        init.max_retransmits = js.max_retransmits;
        if let Some(v) = js.protocol {
            init.protocol = v;
        }
        if let Some(v) = js.negotiated {
            init.negotiated = v;
        }
        if let Some(v) = js.id {
            init.id = v;
        }
        init
    }
}

struct Shared {
    sink: EventSink,
    buffered_amount_low_threshold: AtomicU64,
    // Kept here like a browser does (grows on send, shrinks as libwebrtc reports bytes sent), so
    // neither JS nor the observer makes a blocking call to the network thread to read it.
    buffered_amount: AtomicU64,
}

#[napi(js_name = "NSCRTCDataChannel")]
#[derive(Clone)]
pub struct NSCRTCDataChannel {
    inner: DataChannel,
    shared: Arc<Shared>,
}

impl NSCRTCDataChannel {
    /// Listens immediately; events are buffered until `setEventHandler`.
    pub(crate) fn wrap(inner: DataChannel) -> Self {
        let shared = Arc::new(Shared {
            sink: EventSink::default(),
            buffered_amount_low_threshold: AtomicU64::new(0),
            buffered_amount: AtomicU64::new(0),
        });

        let s = shared.clone();
        inner.on_state_change(Some(Box::new(move |state| {
            let kind = match state {
                DataChannelState::Connecting => return,
                DataChannelState::Open => "open",
                DataChannelState::Closing => "closing",
                DataChannelState::Closed => {
                    s.sink.close(Some(JsEvent::new("close")));
                    return;
                }
            };
            s.sink.emit(JsEvent::new(kind));
        })));

        let s = shared.clone();
        inner.on_message(Some(Box::new(move |buffer| {
            let data = if buffer.binary {
                EventValue::Bytes(buffer.data.to_vec())
            } else {
                EventValue::Str(String::from_utf8_lossy(buffer.data).into_owned())
            };
            s.sink.emit(JsEvent::new("message").with("data", data));
        })));

        let s = shared.clone();
        inner.on_buffered_amount_change(Some(Box::new(move |sent| {
            let previous = s
                .buffered_amount
                .fetch_update(Ordering::AcqRel, Ordering::Acquire, |amount| Some(amount.saturating_sub(sent)))
                .unwrap_or(0);
            let current = previous.saturating_sub(sent);
            let threshold = s.buffered_amount_low_threshold.load(Ordering::Relaxed);
            if previous > threshold && current <= threshold {
                s.sink.emit(JsEvent::new("bufferedamountlow"));
            }
        })));

        Self { inner, shared }
    }
}

#[napi]
impl NSCRTCDataChannel {
    #[napi]
    pub fn set_event_handler(&self, handler: Option<Function<'_, JsEvent, Unknown<'static>>>) -> Result<()> {
        self.shared.sink.set(handler)
    }

    #[napi(getter)]
    pub fn label(&self) -> String {
        self.inner.label()
    }

    #[napi(getter)]
    pub fn id(&self) -> Option<i32> {
        let id = self.inner.id();
        (id >= 0).then_some(id)
    }

    #[napi(getter)]
    pub fn ready_state(&self) -> &'static str {
        data_channel_state(self.inner.state())
    }

    #[napi(getter)]
    pub fn buffered_amount(&self) -> f64 {
        self.shared.buffered_amount.load(Ordering::Acquire) as f64
    }

    #[napi(getter)]
    pub fn get_buffered_amount_low_threshold(&self) -> f64 {
        self.shared.buffered_amount_low_threshold.load(Ordering::Relaxed) as f64
    }

    #[napi(setter)]
    pub fn set_buffered_amount_low_threshold(&self, value: f64) {
        self.shared.buffered_amount_low_threshold.store(value.max(0.0) as u64, Ordering::Relaxed);
    }

    #[napi]
    pub fn send(&self, data: Either<String, Uint8Array>) -> Result<()> {
        if self.inner.state() != DataChannelState::Open {
            return Err(dom_error("InvalidStateError", "RTCDataChannel.readyState is not 'open'"));
        }
        let (bytes, binary): (&[u8], bool) = match &data {
            Either::A(text) => (text.as_bytes(), false),
            Either::B(bytes) => (bytes, true),
        };
        self.shared.buffered_amount.fetch_add(bytes.len() as u64, Ordering::AcqRel);
        self.inner.send(bytes, binary).map_err(|e| {
            let len = bytes.len() as u64;
            let _ = self
                .shared
                .buffered_amount
                .fetch_update(Ordering::AcqRel, Ordering::Acquire, |amount| Some(amount.saturating_sub(len)));
            dom_error("OperationError", e)
        })
    }

    #[napi]
    pub fn close(&self) {
        self.inner.close();
    }
}
