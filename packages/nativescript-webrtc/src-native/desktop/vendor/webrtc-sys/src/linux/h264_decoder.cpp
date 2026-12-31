#include "h264_decoder.h"

#include <dlfcn.h>
#include <va/va.h>

#include <algorithm>
#include <optional>
#include <utility>
#include <vector>

#include "api/make_ref_counted.h"
#include "api/video/video_frame.h"
#include "api/video_codecs/h264_profile_level_id.h"
#include "api/video_codecs/video_decoder_software_fallback_wrapper.h"
#include "h264_references.h"
#include "h264_syntax.h"
#include "modules/video_coding/include/video_error_codes.h"
#include "rtc_base/logging.h"
#include "vaapi_frame_buffer.h"

namespace livekit_ffi {

namespace {

constexpr uint8_t kZigzag4x4[16] = {0, 1,  4,  8,  5, 2,  3,  6,
                                    9, 12, 13, 10, 7, 11, 14, 15};
constexpr uint8_t kZigzag8x8[64] = {
    0,  1,  8,  16, 9,  2,  3,  10, 17, 24, 32, 25, 18, 11, 4,  5,
    12, 19, 26, 33, 40, 48, 41, 34, 27, 20, 13, 6,  7,  14, 21, 28,
    35, 42, 49, 56, 57, 50, 43, 36, 29, 22, 15, 23, 30, 37, 44, 51,
    58, 59, 52, 45, 38, 31, 39, 46, 53, 60, 61, 54, 47, 55, 62, 63};
constexpr size_t kMaxSurfaces = 48;

VAPictureH264 NoPicture() {
  VAPictureH264 picture = {};
  picture.picture_id = VA_INVALID_SURFACE;
  picture.flags = VA_PICTURE_H264_INVALID;
  return picture;
}

VASurfaceID IdOf(const std::shared_ptr<void>& surface) {
  return static_cast<const VaapiSurface*>(surface.get())->id();
}

VAPictureH264 Describe(const h264::Picture& picture, VASurfaceID surface) {
  VAPictureH264 out = {};
  out.picture_id = surface;
  out.frame_idx = picture.long_term ? picture.long_term_idx : picture.frame_num;
  out.flags = picture.long_term ? VA_PICTURE_H264_LONG_TERM_REFERENCE
                                : VA_PICTURE_H264_SHORT_TERM_REFERENCE;
  out.TopFieldOrderCnt = picture.top;
  out.BottomFieldOrderCnt = picture.bottom;
  return out;
}

class LinuxH264Decoder : public webrtc::VideoDecoder {
 public:
  ~LinuxH264Decoder() override { Release(); }

  bool Configure(const Settings& settings) override {
    Release();
    if (settings.codec_type() != webrtc::kVideoCodecH264) {
      return false;
    }
    display_ = VaapiDisplay::Open();
    if (!display_) {
      return false;
    }
    VAConfigAttrib format = {VAConfigAttribRTFormat, VA_RT_FORMAT_YUV420};
    if (vaCreateConfig(display_->get(), display_->profile(), VAEntrypointVLD,
                       &format, 1, &config_) != VA_STATUS_SUCCESS) {
      config_ = VA_INVALID_ID;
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
    DestroyContext();
    if (config_ != VA_INVALID_ID) {
      vaDestroyConfig(display_->get(), config_);
      config_ = VA_INVALID_ID;
    }
    display_.reset();
    sets_ = h264::ParameterSets();
    return WEBRTC_VIDEO_CODEC_OK;
  }

  int32_t Decode(const webrtc::EncodedImage& image,
                 int64_t /*render_time_ms*/) override {
    if (!display_ || !callback_) {
      return WEBRTC_VIDEO_CODEC_UNINITIALIZED;
    }
    if (!image.data() || image.size() == 0) {
      return WEBRTC_VIDEO_CODEC_ERR_PARAMETER;
    }
    std::vector<h264::Nal> nals;
    std::vector<h264::Slice> slices;
    for (const h264::Nal& nal : h264::SplitNals(image.data(), image.size())) {
      if (nal.type() == 7 && !sets_.AddSps(nal)) {
        return WEBRTC_VIDEO_CODEC_FALLBACK_SOFTWARE;
      }
      if (nal.type() == 8 && !sets_.AddPps(nal)) {
        return WEBRTC_VIDEO_CODEC_FALLBACK_SOFTWARE;
      }
      if (nal.type() != 1 && nal.type() != 5) {
        continue;
      }
      std::optional<h264::Slice> slice = sets_.ParseSlice(nal);
      if (!slice) {
        return WEBRTC_VIDEO_CODEC_FALLBACK_SOFTWARE;
      }
      if (slice->redundant_pic_cnt == 0) {
        nals.push_back(nal);
        slices.push_back(*std::move(slice));
      }
    }
    if (slices.empty()) {
      return WEBRTC_VIDEO_CODEC_ERROR;
    }

    const h264::Slice& first = slices.front();
    const h264::Pps& pps = *sets_.pps(first.pps_id);
    const h264::Sps& sps = *sets_.sps(pps.sps_id);
    if (!PrepareContext(sps)) {
      return WEBRTC_VIDEO_CODEC_FALLBACK_SOFTWARE;
    }
    if (!references_.Start(sps, first)) {
      return WEBRTC_VIDEO_CODEC_ERROR;
    }
    std::shared_ptr<VaapiSurface> surface = TakeSurface();
    if (!surface || !Submit(sps, pps, nals, slices, *surface)) {
      RTC_LOG(LS_WARNING) << "H.264 hardware decoding failed";
      return WEBRTC_VIDEO_CODEC_FALLBACK_SOFTWARE;
    }
    references_.Finish(first, surface);

    webrtc::VideoFrame frame =
        webrtc::VideoFrame::Builder()
            .set_video_frame_buffer(webrtc::make_ref_counted<VaapiFrameBuffer>(
                std::move(surface), coded_width_, coded_height_, sps.crop_left,
                sps.crop_top, sps.width(), sps.height(), sps.matrix == 1,
                sps.full_range))
            .set_timestamp_rtp(image.RtpTimestamp())
            .set_color_space(image.ColorSpace()
                                 ? std::make_optional(*image.ColorSpace())
                                 : std::nullopt)
            .build();
    callback_->Decoded(
        frame, std::nullopt,
        static_cast<uint8_t>(std::clamp(pps.init_qp + first.qp_delta, 0, 51)));
    return WEBRTC_VIDEO_CODEC_OK;
  }

  DecoderInfo GetDecoderInfo() const override {
    DecoderInfo info;
    info.implementation_name = "VA-API";
    info.is_hardware_accelerated = true;
    return info;
  }

 private:
  void DestroyContext() {
    references_.Clear();
    surfaces_.clear();
    if (context_ != VA_INVALID_ID) {
      vaDestroyContext(display_->get(), context_);
      context_ = VA_INVALID_ID;
    }
    coded_width_ = 0;
    coded_height_ = 0;
  }

  bool PrepareContext(const h264::Sps& sps) {
    const int width = sps.width_in_mbs * 16;
    const int height = sps.height_in_mbs * 16;
    if (context_ != VA_INVALID_ID && width == coded_width_ &&
        height == coded_height_) {
      return true;
    }
    DestroyContext();
    if (!display_->Takes(width, height) ||
        vaCreateContext(display_->get(), config_, width, height, VA_PROGRESSIVE,
                        nullptr, 0, &context_) != VA_STATUS_SUCCESS) {
      context_ = VA_INVALID_ID;
      return false;
    }
    coded_width_ = width;
    coded_height_ = height;
    return true;
  }

  std::shared_ptr<VaapiSurface> TakeSurface() {
    for (const std::shared_ptr<VaapiSurface>& surface : surfaces_) {
      if (surface.use_count() == 1) {
        return surface;
      }
    }
    if (surfaces_.size() >= kMaxSurfaces) {
      return nullptr;
    }
    std::shared_ptr<VaapiSurface> surface =
        VaapiSurface::Create(display_, coded_width_, coded_height_);
    if (surface) {
      surfaces_.push_back(surface);
    }
    return surface;
  }

  bool Submit(const h264::Sps& sps,
              const h264::Pps& pps,
              const std::vector<h264::Nal>& nals,
              const std::vector<h264::Slice>& slices,
              const VaapiSurface& surface) {
    std::vector<VABufferID> buffers;
    bool ok = Add(buffers, VAPictureParameterBufferType,
                  PictureParameters(sps, pps, slices.front(), surface)) &&
              Add(buffers, VAIQMatrixBufferType, Scaling(pps));
    for (size_t i = 0; ok && i < slices.size(); i++) {
      VASliceParameterBufferH264 parameters = {};
      ok = SliceParameters(slices[i], nals[i], parameters) &&
           Add(buffers, VASliceParameterBufferType, parameters) &&
           AddData(buffers, VASliceDataBufferType, nals[i].data, nals[i].size);
    }
    const VADisplay display = display_->get();
    ok = ok && vaBeginPicture(display, context_, surface.id()) ==
                   VA_STATUS_SUCCESS;
    if (ok) {
      const bool rendered =
          vaRenderPicture(display, context_, buffers.data(),
                          static_cast<int>(buffers.size())) ==
          VA_STATUS_SUCCESS;
      ok = vaEndPicture(display, context_) == VA_STATUS_SUCCESS && rendered;
    }
    for (VABufferID buffer : buffers) {
      vaDestroyBuffer(display, buffer);
    }
    return ok;
  }

  bool AddData(std::vector<VABufferID>& buffers,
               VABufferType type,
               const void* data,
               size_t size) {
    VABufferID buffer = VA_INVALID_ID;
    if (vaCreateBuffer(display_->get(), context_, type,
                       static_cast<unsigned int>(size), 1,
                       const_cast<void*>(data), &buffer) != VA_STATUS_SUCCESS) {
      return false;
    }
    buffers.push_back(buffer);
    return true;
  }

  template <typename Parameters>
  bool Add(std::vector<VABufferID>& buffers,
           VABufferType type,
           const Parameters& parameters) {
    return AddData(buffers, type, &parameters, sizeof(parameters));
  }

  VAPictureParameterBufferH264 PictureParameters(
      const h264::Sps& sps,
      const h264::Pps& pps,
      const h264::Slice& slice,
      const VaapiSurface& surface) const {
    VAPictureParameterBufferH264 out = {};
    out.CurrPic = Describe(references_.current(), surface.id());
    if (!slice.ref_idc) {
      out.CurrPic.flags = 0;
    }
    std::fill(std::begin(out.ReferenceFrames), std::end(out.ReferenceFrames),
              NoPicture());
    size_t count = 0;
    for (const h264::Picture& picture : references_.pictures()) {
      if (picture.surface && count < std::size(out.ReferenceFrames)) {
        out.ReferenceFrames[count++] = Describe(picture, IdOf(picture.surface));
      }
    }
    out.picture_width_in_mbs_minus1 = sps.width_in_mbs - 1;
    out.picture_height_in_mbs_minus1 = sps.height_in_mbs - 1;
    out.num_ref_frames = sps.max_ref_frames;
    out.seq_fields.bits.chroma_format_idc = 1;
    out.seq_fields.bits.gaps_in_frame_num_value_allowed_flag =
        sps.gaps_in_frame_num_allowed;
    out.seq_fields.bits.frame_mbs_only_flag = 1;
    out.seq_fields.bits.direct_8x8_inference_flag = sps.direct_8x8_inference;
    out.seq_fields.bits.MinLumaBiPredSize8x8 = sps.level >= 31;
    out.seq_fields.bits.log2_max_frame_num_minus4 = sps.log2_max_frame_num - 4;
    out.seq_fields.bits.pic_order_cnt_type = sps.poc_type;
    out.seq_fields.bits.log2_max_pic_order_cnt_lsb_minus4 =
        sps.log2_max_poc_lsb - 4;
    out.seq_fields.bits.delta_pic_order_always_zero_flag =
        sps.delta_pic_order_always_zero;
    out.pic_init_qp_minus26 = pps.init_qp - 26;
    out.pic_init_qs_minus26 = pps.init_qs - 26;
    out.chroma_qp_index_offset = pps.chroma_qp_offset;
    out.second_chroma_qp_index_offset = pps.second_chroma_qp_offset;
    out.pic_fields.bits.entropy_coding_mode_flag = pps.cabac;
    out.pic_fields.bits.weighted_pred_flag = pps.weighted_pred;
    out.pic_fields.bits.weighted_bipred_idc = pps.weighted_bipred;
    out.pic_fields.bits.transform_8x8_mode_flag = pps.transform_8x8;
    out.pic_fields.bits.constrained_intra_pred_flag =
        pps.constrained_intra_pred;
    out.pic_fields.bits.pic_order_present_flag = pps.bottom_field_pic_order;
    out.pic_fields.bits.deblocking_filter_control_present_flag =
        pps.deblocking_control;
    out.pic_fields.bits.redundant_pic_cnt_present_flag = pps.redundant_pic_cnt;
    out.pic_fields.bits.reference_pic_flag = slice.ref_idc != 0;
    out.frame_num = slice.frame_num;
    return out;
  }

  static VAIQMatrixBufferH264 Scaling(const h264::Pps& pps) {
    VAIQMatrixBufferH264 out = {};
    for (int i = 0; i < 6; i++) {
      for (int j = 0; j < 16; j++) {
        out.ScalingList4x4[i][kZigzag4x4[j]] = pps.scaling.small[i][j];
      }
    }
    for (int i = 0; i < 2; i++) {
      for (int j = 0; j < 64; j++) {
        out.ScalingList8x8[i][kZigzag8x8[j]] = pps.scaling.large[i][j];
      }
    }
    return out;
  }

  bool SliceParameters(const h264::Slice& slice,
                       const h264::Nal& nal,
                       VASliceParameterBufferH264& out) const {
    out.slice_data_size = static_cast<uint32_t>(nal.size);
    out.slice_data_flag = VA_SLICE_DATA_FLAG_ALL;
    out.slice_data_bit_offset = static_cast<uint16_t>(slice.data_bit_offset);
    out.first_mb_in_slice = static_cast<uint16_t>(slice.first_mb);
    out.slice_type = static_cast<uint8_t>(slice.kind);
    out.cabac_init_idc = static_cast<uint8_t>(slice.cabac_init_idc);
    out.slice_qp_delta = static_cast<int8_t>(slice.qp_delta);
    out.disable_deblocking_filter_idc =
        static_cast<uint8_t>(slice.disable_deblocking);
    out.slice_alpha_c0_offset_div2 =
        static_cast<int8_t>(slice.alpha_offset_div2);
    out.slice_beta_offset_div2 = static_cast<int8_t>(slice.beta_offset_div2);
    std::fill(std::begin(out.RefPicList0), std::end(out.RefPicList0),
              NoPicture());
    std::fill(std::begin(out.RefPicList1), std::end(out.RefPicList1),
              NoPicture());
    if (slice.kind != h264::SliceKind::kP) {
      return true;
    }

    out.num_ref_idx_l0_active_minus1 = static_cast<uint8_t>(slice.ref_count - 1);
    const h264::Picture* any = nullptr;
    for (const h264::Picture& picture : references_.pictures()) {
      if (picture.surface) {
        any = &picture;
      }
    }
    if (!any) {
      return false;
    }
    const std::vector<std::optional<h264::Picture>> list =
        references_.List(slice);
    for (size_t i = 0; i < list.size() && i < std::size(out.RefPicList0); i++) {
      const h264::Picture& picture =
          list[i] && list[i]->surface ? *list[i] : *any;
      out.RefPicList0[i] = Describe(picture, IdOf(picture.surface));
    }
    if (!slice.weights.empty()) {
      out.luma_log2_weight_denom =
          static_cast<uint8_t>(slice.luma_log2_weight_denom);
      out.chroma_log2_weight_denom =
          static_cast<uint8_t>(slice.chroma_log2_weight_denom);
      out.luma_weight_l0_flag = 1;
      out.chroma_weight_l0_flag = 1;
      for (size_t i = 0; i < slice.weights.size() && i < 32; i++) {
        const h264::PredWeight& weight = slice.weights[i];
        out.luma_weight_l0[i] = static_cast<int16_t>(weight.luma_weight);
        out.luma_offset_l0[i] = static_cast<int16_t>(weight.luma_offset);
        for (int plane = 0; plane < 2; plane++) {
          out.chroma_weight_l0[i][plane] =
              static_cast<int16_t>(weight.chroma_weight[plane]);
          out.chroma_offset_l0[i][plane] =
              static_cast<int16_t>(weight.chroma_offset[plane]);
        }
      }
    }
    return true;
  }

  std::shared_ptr<VaapiDisplay> display_;
  VAConfigID config_ = VA_INVALID_ID;
  VAContextID context_ = VA_INVALID_ID;
  int coded_width_ = 0;
  int coded_height_ = 0;
  std::vector<std::shared_ptr<VaapiSurface>> surfaces_;
  h264::ParameterSets sets_;
  h264::References references_;
  webrtc::DecodedImageCallback* callback_ = nullptr;
};

bool IsHardwareDecodingAvailable() {
  static const bool available = [] {
    for (const char* library : {"libva.so.2", "libva-drm.so.2"}) {
      if (!dlopen(library, RTLD_LAZY | RTLD_LOCAL)) {
        return false;
      }
    }
    return VaapiDisplay::Open() != nullptr;
  }();
  return available;
}

}  // namespace

std::unique_ptr<webrtc::VideoDecoder> CreateLinuxH264Decoder(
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
      env, std::move(software), std::make_unique<LinuxH264Decoder>());
}

}  // namespace livekit_ffi
