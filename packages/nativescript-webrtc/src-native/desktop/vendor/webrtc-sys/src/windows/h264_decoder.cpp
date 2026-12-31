#include "h264_decoder.h"

#ifndef NOMINMAX
#define NOMINMAX
#endif

#include <windows.h>

#include <codecapi.h>
#include <d3d11.h>
#include <d3d11_4.h>
#include <mfapi.h>
#include <mferror.h>
#include <mfidl.h>
#include <mftransform.h>
#include <wmcodecdsp.h>
#include <wrl/client.h>

#include <algorithm>
#include <cstring>
#include <optional>
#include <utility>

#include "api/make_ref_counted.h"
#include "api/video/video_frame.h"
#include "api/video_codecs/h264_profile_level_id.h"
#include "api/video_codecs/video_decoder_software_fallback_wrapper.h"
#include "common_video/h264/h264_bitstream_parser.h"
#include "d3d11_frame_buffer.h"
#include "modules/video_coding/include/video_error_codes.h"
#include "rtc_base/logging.h"

namespace livekit_ffi {

namespace {

using Microsoft::WRL::ComPtr;

struct MediaFoundation {
  decltype(&MFStartup) Startup = nullptr;
  decltype(&MFCreateDXGIDeviceManager) CreateDXGIDeviceManager = nullptr;
  decltype(&MFCreateMediaType) CreateMediaType = nullptr;
  decltype(&MFCreateMemoryBuffer) CreateMemoryBuffer = nullptr;
  decltype(&MFCreateSample) CreateSample = nullptr;

  static const MediaFoundation* Get() {
    static const std::optional<MediaFoundation> instance = Load();
    return instance ? &*instance : nullptr;
  }

 private:
  static std::optional<MediaFoundation> Load() {
    HMODULE module =
        LoadLibraryExW(L"mfplat.dll", nullptr, LOAD_LIBRARY_SEARCH_SYSTEM32);
    if (!module) {
      return std::nullopt;
    }
    MediaFoundation mf;
    auto find = [module](auto& function, const char* name) {
      function = reinterpret_cast<std::decay_t<decltype(function)>>(
          GetProcAddress(module, name));
      return function != nullptr;
    };
    if (!find(mf.Startup, "MFStartup") ||
        !find(mf.CreateDXGIDeviceManager, "MFCreateDXGIDeviceManager") ||
        !find(mf.CreateMediaType, "MFCreateMediaType") ||
        !find(mf.CreateMemoryBuffer, "MFCreateMemoryBuffer") ||
        !find(mf.CreateSample, "MFCreateSample")) {
      return std::nullopt;
    }
    CO_MTA_USAGE_COOKIE cookie;
    if (FAILED(CoIncrementMTAUsage(&cookie)) ||
        FAILED(mf.Startup(MF_VERSION, MFSTARTUP_LITE))) {
      return std::nullopt;
    }
    return mf;
  }
};

ComPtr<ID3D11Device> CreateVideoDevice() {
  ComPtr<ID3D11Device> device;
  if (FAILED(D3D11CreateDevice(nullptr, D3D_DRIVER_TYPE_HARDWARE, nullptr,
                               D3D11_CREATE_DEVICE_VIDEO_SUPPORT |
                                   D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                               nullptr, 0, D3D11_SDK_VERSION, &device, nullptr,
                               nullptr))) {
    return nullptr;
  }
  ComPtr<ID3D11VideoDevice> video;
  BOOL supported = FALSE;
  if (FAILED(device.As(&video)) ||
      FAILED(video->CheckVideoDecoderFormat(
          &D3D11_DECODER_PROFILE_H264_VLD_NOFGT, DXGI_FORMAT_NV12,
          &supported)) ||
      !supported) {
    return nullptr;
  }
  ComPtr<ID3D11Multithread> multithread;
  if (FAILED(device.As(&multithread))) {
    return nullptr;
  }
  multithread->SetMultithreadProtected(TRUE);
  return device;
}

bool CanDecode(ID3D11Device* device, UINT width, UINT height) {
  ComPtr<ID3D11VideoDevice> video;
  if (FAILED(device->QueryInterface(IID_PPV_ARGS(&video)))) {
    return false;
  }
  const D3D11_VIDEO_DECODER_DESC desc = {D3D11_DECODER_PROFILE_H264_VLD_NOFGT,
                                         width, height, DXGI_FORMAT_NV12};
  D3D11_VIDEO_DECODER_CONFIG config;
  ComPtr<ID3D11VideoDecoder> decoder;
  return SUCCEEDED(video->GetVideoDecoderConfig(&desc, 0, &config)) &&
         SUCCEEDED(video->CreateVideoDecoder(&desc, &config, &decoder));
}

class WindowsH264Decoder : public webrtc::VideoDecoder {
 public:
  explicit WindowsH264Decoder(const MediaFoundation& mf) : mf_(mf) {}
  ~WindowsH264Decoder() override { Release(); }

  bool Configure(const Settings& settings) override {
    Release();
    if (settings.codec_type() != webrtc::kVideoCodecH264 || !Start()) {
      Release();
      return false;
    }
    return true;
  }

  int32_t RegisterDecodeCompleteCallback(
      webrtc::DecodedImageCallback* callback) override {
    callback_ = callback;
    return WEBRTC_VIDEO_CODEC_OK;
  }

  int32_t Release() override {
    transform_.Reset();
    manager_.Reset();
    pool_.reset();
    context_.Reset();
    device_.Reset();
    timestamp_.reset();
    return WEBRTC_VIDEO_CODEC_OK;
  }

  int32_t Decode(const webrtc::EncodedImage& image,
                 int64_t /*render_time_ms*/) override {
    if (!transform_ || !callback_) {
      return WEBRTC_VIDEO_CODEC_UNINITIALIZED;
    }
    if (!image.data() || image.size() == 0) {
      return WEBRTC_VIDEO_CODEC_ERR_PARAMETER;
    }
    parser_.ParseBitstream(image);
    color_space_ = image.ColorSpace() ? std::make_optional(*image.ColorSpace())
                                      : std::nullopt;

    ComPtr<IMFSample> sample = CreateInput(image);
    if (!sample) {
      return WEBRTC_VIDEO_CODEC_FALLBACK_SOFTWARE;
    }
    HRESULT result = transform_->ProcessInput(0, sample.Get(), 0);
    if (result == MF_E_NOTACCEPTING) {
      if (!DeliverOutputs()) {
        return WEBRTC_VIDEO_CODEC_FALLBACK_SOFTWARE;
      }
      result = transform_->ProcessInput(0, sample.Get(), 0);
    }
    if (FAILED(result) || !DeliverOutputs()) {
      RTC_LOG(LS_WARNING) << "H.264 hardware decoding failed: " << result;
      return WEBRTC_VIDEO_CODEC_FALLBACK_SOFTWARE;
    }
    return WEBRTC_VIDEO_CODEC_OK;
  }

  DecoderInfo GetDecoderInfo() const override {
    DecoderInfo info;
    info.implementation_name = "MediaFoundation";
    info.is_hardware_accelerated = true;
    return info;
  }

 private:
  bool Start() {
    device_ = CreateVideoDevice();
    if (!device_) {
      return false;
    }
    device_->GetImmediateContext(&context_);
    pool_ = std::make_shared<D3D11PicturePool>(device_.Get());

    UINT token = 0;
    if (FAILED(mf_.CreateDXGIDeviceManager(&token, &manager_)) ||
        FAILED(manager_->ResetDevice(device_.Get(), token)) ||
        FAILED(CoCreateInstance(CLSID_MSH264DecoderMFT, nullptr,
                                CLSCTX_INPROC_SERVER,
                                IID_PPV_ARGS(&transform_)))) {
      return false;
    }

    ComPtr<IMFAttributes> attributes;
    UINT32 aware = FALSE;
    if (FAILED(transform_->GetAttributes(&attributes)) ||
        FAILED(attributes->GetUINT32(MF_SA_D3D11_AWARE, &aware)) || !aware ||
        FAILED(attributes->SetUINT32(CODECAPI_AVLowLatencyMode, TRUE)) ||
        FAILED(attributes->SetUINT32(CODECAPI_AVDecVideoAcceleration_H264,
                                     TRUE)) ||
        FAILED(transform_->ProcessMessage(
            MFT_MESSAGE_SET_D3D_MANAGER,
            reinterpret_cast<ULONG_PTR>(manager_.Get())))) {
      return false;
    }

    ComPtr<IMFMediaType> input;
    if (FAILED(mf_.CreateMediaType(&input)) ||
        FAILED(input->SetGUID(MF_MT_MAJOR_TYPE, MFMediaType_Video)) ||
        FAILED(input->SetGUID(MF_MT_SUBTYPE, MFVideoFormat_H264)) ||
        FAILED(input->SetUINT32(MF_MT_INTERLACE_MODE,
                                MFVideoInterlace_MixedInterlaceOrProgressive)) ||
        FAILED(transform_->SetInputType(0, input.Get(), 0)) ||
        !SelectOutput()) {
      return false;
    }
    return SUCCEEDED(transform_->ProcessMessage(
               MFT_MESSAGE_NOTIFY_BEGIN_STREAMING, 0)) &&
           SUCCEEDED(transform_->ProcessMessage(
               MFT_MESSAGE_NOTIFY_START_OF_STREAM, 0));
  }

  bool SelectOutput() {
    for (DWORD i = 0;; i++) {
      ComPtr<IMFMediaType> type;
      GUID subtype;
      if (FAILED(transform_->GetOutputAvailableType(0, i, &type)) ||
          FAILED(type->GetGUID(MF_MT_SUBTYPE, &subtype))) {
        return false;
      }
      if (subtype != MFVideoFormat_NV12) {
        continue;
      }
      if (FAILED(transform_->SetOutputType(0, type.Get(), 0))) {
        return false;
      }
      MFVideoArea area;
      UINT32 width = 0;
      UINT32 height = 0;
      if (FAILED(MFGetAttributeSize(type.Get(), MF_MT_FRAME_SIZE, &width,
                                    &height)) ||
          !CanDecode(device_.Get(), width, height)) {
        return false;
      }
      if (SUCCEEDED(type->GetBlob(MF_MT_MINIMUM_DISPLAY_APERTURE,
                                  reinterpret_cast<UINT8*>(&area), sizeof(area),
                                  nullptr))) {
        crop_ = {area.OffsetX.value, area.OffsetY.value,
                 area.OffsetX.value + area.Area.cx,
                 area.OffsetY.value + area.Area.cy};
      } else {
        crop_ = {0, 0, static_cast<LONG>(width), static_cast<LONG>(height)};
      }
      bt709_ = MFGetAttributeUINT32(type.Get(), MF_MT_YUV_MATRIX, 0) ==
               MFVideoTransferMatrix_BT709;
      full_range_ = MFGetAttributeUINT32(type.Get(), MF_MT_VIDEO_NOMINAL_RANGE,
                                         0) == MFNominalRange_0_255;
      MFT_OUTPUT_STREAM_INFO info;
      return SUCCEEDED(transform_->GetOutputStreamInfo(0, &info)) &&
             (info.dwFlags & MFT_OUTPUT_STREAM_PROVIDES_SAMPLES);
    }
  }

  ComPtr<IMFSample> CreateInput(const webrtc::EncodedImage& image) {
    const DWORD size = static_cast<DWORD>(image.size());
    ComPtr<IMFMediaBuffer> buffer;
    ComPtr<IMFSample> sample;
    BYTE* data = nullptr;
    if (FAILED(mf_.CreateMemoryBuffer(size, &buffer)) ||
        FAILED(buffer->Lock(&data, nullptr, nullptr))) {
      return nullptr;
    }
    memcpy(data, image.data(), size);
    buffer->Unlock();
    const int64_t last = timestamp_.value_or(image.RtpTimestamp());
    timestamp_ = last + static_cast<int32_t>(image.RtpTimestamp() -
                                             static_cast<uint32_t>(last));
    if (FAILED(buffer->SetCurrentLength(size)) ||
        FAILED(mf_.CreateSample(&sample)) ||
        FAILED(sample->AddBuffer(buffer.Get())) ||
        FAILED(sample->SetSampleTime(*timestamp_ * 1000 / 9))) {
      return nullptr;
    }
    return sample;
  }

  bool DeliverOutputs() {
    for (;;) {
      MFT_OUTPUT_DATA_BUFFER output = {};
      DWORD status = 0;
      const HRESULT result = transform_->ProcessOutput(0, 1, &output, &status);
      ComPtr<IMFSample> sample;
      sample.Attach(output.pSample);
      ComPtr<IMFCollection> events;
      events.Attach(output.pEvents);
      if (result == MF_E_TRANSFORM_NEED_MORE_INPUT) {
        return true;
      }
      if (result == MF_E_TRANSFORM_STREAM_CHANGE) {
        if (!SelectOutput()) {
          return false;
        }
        continue;
      }
      if (FAILED(result) || !sample || !Deliver(sample.Get())) {
        return false;
      }
    }
  }

  bool Deliver(IMFSample* sample) {
    ComPtr<IMFMediaBuffer> buffer;
    ComPtr<IMFDXGIBuffer> dxgi;
    ComPtr<ID3D11Texture2D> texture;
    UINT index = 0;
    LONGLONG time = 0;
    if (FAILED(sample->GetSampleTime(&time)) ||
        FAILED(sample->GetBufferByIndex(0, &buffer)) ||
        FAILED(buffer.As(&dxgi)) ||
        FAILED(dxgi->GetResource(IID_PPV_ARGS(&texture))) ||
        FAILED(dxgi->GetSubresourceIndex(&index))) {
      return false;
    }

    D3D11_TEXTURE2D_DESC desc;
    texture->GetDesc(&desc);
    const int width = crop_.right - crop_.left;
    const int height = crop_.bottom - crop_.top;
    if (width <= 0 || height <= 0 || crop_.left < 0 || crop_.top < 0 ||
        static_cast<UINT>(crop_.right) > desc.Width ||
        static_cast<UINT>(crop_.bottom) > desc.Height) {
      return false;
    }
    const D3D11_BOX box = {static_cast<UINT>(crop_.left) & ~1u,
                           static_cast<UINT>(crop_.top) & ~1u,
                           0,
                           (static_cast<UINT>(crop_.right) + 1) & ~1u,
                           (static_cast<UINT>(crop_.bottom) + 1) & ~1u,
                           1};
    ComPtr<ID3D11Texture2D> picture =
        pool_->Take(box.right - box.left, box.bottom - box.top);
    if (!picture) {
      return false;
    }
    context_->CopySubresourceRegion(picture.Get(), 0, 0, 0, 0, texture.Get(),
                                    index, &box);
    context_->Flush();

    webrtc::VideoFrame frame =
        webrtc::VideoFrame::Builder()
            .set_video_frame_buffer(webrtc::make_ref_counted<D3D11FrameBuffer>(
                pool_, std::move(picture), width, height, bt709_, full_range_))
            .set_timestamp_rtp(static_cast<uint32_t>((time * 9 + 500) / 1000))
            .set_color_space(color_space_)
            .build();
    std::optional<uint8_t> qp;
    if (std::optional<int> slice = parser_.GetLastSliceQp()) {
      qp = static_cast<uint8_t>(std::clamp(*slice, 0, 51));
    }
    callback_->Decoded(frame, std::nullopt, qp);
    return true;
  }

  const MediaFoundation& mf_;
  ComPtr<ID3D11Device> device_;
  ComPtr<ID3D11DeviceContext> context_;
  std::shared_ptr<D3D11PicturePool> pool_;
  ComPtr<IMFDXGIDeviceManager> manager_;
  ComPtr<IMFTransform> transform_;
  RECT crop_ = {};
  bool bt709_ = false;
  bool full_range_ = false;
  std::optional<int64_t> timestamp_;
  std::optional<webrtc::ColorSpace> color_space_;
  webrtc::H264BitstreamParser parser_;
  webrtc::DecodedImageCallback* callback_ = nullptr;
};

bool IsHardwareDecodingAvailable() {
  static const bool available =
      MediaFoundation::Get() != nullptr && CreateVideoDevice() != nullptr;
  return available;
}

}  // namespace

std::unique_ptr<webrtc::VideoDecoder> CreateWindowsH264Decoder(
    const webrtc::Environment& env,
    const webrtc::SdpVideoFormat& format,
    std::unique_ptr<webrtc::VideoDecoder> software) {
  const std::optional<webrtc::H264ProfileLevelId> profile =
      webrtc::ParseSdpForH264ProfileLevelId(format.parameters);
  if (!software || !profile ||
      profile->profile == webrtc::H264Profile::kProfilePredictiveHigh444 ||
      !IsHardwareDecodingAvailable()) {
    return software;
  }
  return webrtc::CreateVideoDecoderSoftwareFallbackWrapper(
      env, std::move(software),
      std::make_unique<WindowsH264Decoder>(*MediaFoundation::Get()));
}

}  // namespace livekit_ffi
