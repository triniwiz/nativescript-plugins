#pragma once

#include <memory>

#include "api/environment/environment.h"
#include "api/video_codecs/sdp_video_format.h"
#include "api/video_codecs/video_decoder.h"

namespace livekit_ffi {

std::unique_ptr<webrtc::VideoDecoder> CreateWindowsH264Decoder(
    const webrtc::Environment& env,
    const webrtc::SdpVideoFormat& format,
    std::unique_ptr<webrtc::VideoDecoder> software);

}  // namespace livekit_ffi
