#pragma once

#include <va/va.h>

#include <cstdint>
#include <memory>
#include <mutex>

#include "api/scoped_refptr.h"
#include "api/video/i420_buffer.h"
#include "api/video/video_frame_buffer.h"

namespace livekit_ffi {

class VaapiDisplay {
 public:
  static std::shared_ptr<VaapiDisplay> Open();
  ~VaapiDisplay();

  VADisplay get() const { return display_; }
  VAProfile profile() const { return profile_; }
  bool Takes(int width, int height) const;

 private:
  VaapiDisplay() = default;
  bool OpenDevice(const char* path);

  int fd_ = -1;
  VADisplay display_ = nullptr;
  VAProfile profile_ = VAProfileNone;
  int max_width_ = 0;
  int max_height_ = 0;
};

class VaapiSurface {
 public:
  static std::shared_ptr<VaapiSurface> Create(
      std::shared_ptr<VaapiDisplay> display,
      int width,
      int height);
  ~VaapiSurface();

  VASurfaceID id() const { return id_; }
  VADisplay display() const { return display_->get(); }

 private:
  std::shared_ptr<VaapiDisplay> display_;
  VASurfaceID id_ = VA_INVALID_SURFACE;
};

struct DmaBufPicture {
  uint32_t fourcc;
  uint32_t width;
  uint32_t height;
  uint32_t planes;
  uint64_t modifier;
  int32_t fds[4];
  uint32_t offsets[4];
  uint32_t strides[4];
  bool bt709;
  bool full_range;
};

class VaapiFrameBuffer : public webrtc::VideoFrameBuffer {
 public:
  VaapiFrameBuffer(std::shared_ptr<VaapiSurface> surface,
                   int coded_width,
                   int coded_height,
                   int left,
                   int top,
                   int width,
                   int height,
                   bool bt709,
                   bool full_range);
  ~VaapiFrameBuffer() override;

  Type type() const override { return Type::kNative; }
  int width() const override { return width_; }
  int height() const override { return height_; }
  webrtc::scoped_refptr<webrtc::I420BufferInterface> ToI420() override;

  DmaBufPicture* picture();

 private:
  bool Read(webrtc::I420Buffer& i420);
  void Export();

  std::shared_ptr<VaapiSurface> surface_;
  int coded_width_;
  int coded_height_;
  int left_;
  int top_;
  int width_;
  int height_;
  std::once_flag exported_;
  DmaBufPicture picture_ = {};
  int objects_[4] = {-1, -1, -1, -1};
};

}  // namespace livekit_ffi
