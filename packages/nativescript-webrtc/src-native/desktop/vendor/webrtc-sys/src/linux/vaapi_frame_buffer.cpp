#include "vaapi_frame_buffer.h"

#include <fcntl.h>
#include <unistd.h>
#include <va/va_drm.h>
#include <va/va_drmcommon.h>

#include <algorithm>
#include <string>
#include <vector>

#include "third_party/libyuv/include/libyuv/convert.h"

namespace livekit_ffi {

namespace {

void Ignore(void*, const char*) {}

bool DecodesSlices(VADisplay display, VAProfile profile) {
  std::vector<VAEntrypoint> entrypoints(
      std::max(1, vaMaxNumEntrypoints(display)));
  int count = 0;
  if (vaQueryConfigEntrypoints(display, profile, entrypoints.data(), &count) !=
      VA_STATUS_SUCCESS) {
    return false;
  }
  return std::find(entrypoints.begin(), entrypoints.begin() + count,
                   VAEntrypointVLD) != entrypoints.begin() + count;
}

}  // namespace

std::shared_ptr<VaapiDisplay> VaapiDisplay::Open() {
  for (int i = 128; i < 136; i++) {
    std::shared_ptr<VaapiDisplay> display(new VaapiDisplay());
    if (display->OpenDevice(
            ("/dev/dri/renderD" + std::to_string(i)).c_str())) {
      return display;
    }
  }
  return nullptr;
}

bool VaapiDisplay::OpenDevice(const char* path) {
  fd_ = open(path, O_RDWR | O_CLOEXEC);
  if (fd_ < 0) {
    return false;
  }
  VADisplay display = vaGetDisplayDRM(fd_);
  if (!display) {
    return false;
  }
  display_ = display;
  vaSetErrorCallback(display_, Ignore, nullptr);
  vaSetInfoCallback(display_, Ignore, nullptr);
  int major = 0;
  int minor = 0;
  if (vaInitialize(display_, &major, &minor) != VA_STATUS_SUCCESS ||
      !DecodesSlices(display_, VAProfileH264High)) {
    return false;
  }
  profile_ = VAProfileH264High;
  VAConfigAttrib attributes[] = {{VAConfigAttribRTFormat, 0},
                                 {VAConfigAttribMaxPictureWidth, 0},
                                 {VAConfigAttribMaxPictureHeight, 0}};
  if (vaGetConfigAttributes(display_, profile_, VAEntrypointVLD, attributes,
                            3) != VA_STATUS_SUCCESS ||
      !(attributes[0].value & VA_RT_FORMAT_YUV420)) {
    return false;
  }
  const auto limit = [](const VAConfigAttrib& attribute) {
    return attribute.value == VA_ATTRIB_NOT_SUPPORTED || !attribute.value
               ? 4096
               : static_cast<int>(attribute.value);
  };
  max_width_ = limit(attributes[1]);
  max_height_ = limit(attributes[2]);
  return true;
}

bool VaapiDisplay::Takes(int width, int height) const {
  return width <= max_width_ && height <= max_height_;
}

VaapiDisplay::~VaapiDisplay() {
  if (display_) {
    vaTerminate(display_);
  }
  if (fd_ >= 0) {
    close(fd_);
  }
}

std::shared_ptr<VaapiSurface> VaapiSurface::Create(
    std::shared_ptr<VaapiDisplay> display,
    int width,
    int height) {
  VASurfaceAttrib format = {};
  format.type = VASurfaceAttribPixelFormat;
  format.flags = VA_SURFACE_ATTRIB_SETTABLE;
  format.value.type = VAGenericValueTypeInteger;
  format.value.value.i = VA_FOURCC_NV12;
  std::shared_ptr<VaapiSurface> surface(new VaapiSurface());
  if (vaCreateSurfaces(display->get(), VA_RT_FORMAT_YUV420, width, height,
                       &surface->id_, 1, &format, 1) != VA_STATUS_SUCCESS) {
    surface->id_ = VA_INVALID_SURFACE;
    return nullptr;
  }
  surface->display_ = std::move(display);
  return surface;
}

VaapiSurface::~VaapiSurface() {
  if (id_ != VA_INVALID_SURFACE) {
    vaDestroySurfaces(display_->get(), &id_, 1);
  }
}

VaapiFrameBuffer::VaapiFrameBuffer(std::shared_ptr<VaapiSurface> surface,
                                   int coded_width,
                                   int coded_height,
                                   int left,
                                   int top,
                                   int width,
                                   int height,
                                   bool bt709,
                                   bool full_range)
    : surface_(std::move(surface)),
      coded_width_(coded_width),
      coded_height_(coded_height),
      left_(left),
      top_(top),
      width_(width),
      height_(height) {
  picture_.bt709 = bt709;
  picture_.full_range = full_range;
}

VaapiFrameBuffer::~VaapiFrameBuffer() {
  for (int fd : objects_) {
    if (fd >= 0) {
      close(fd);
    }
  }
}

DmaBufPicture* VaapiFrameBuffer::picture() {
  std::call_once(exported_, [this] { Export(); });
  return picture_.planes ? &picture_ : nullptr;
}

void VaapiFrameBuffer::Export() {
  VADRMPRIMESurfaceDescriptor surface = {};
  if (left_ || top_ ||
      vaSyncSurface(surface_->display(), surface_->id()) !=
          VA_STATUS_SUCCESS ||
      vaExportSurfaceHandle(
          surface_->display(), surface_->id(),
          VA_SURFACE_ATTRIB_MEM_TYPE_DRM_PRIME_2,
          VA_EXPORT_SURFACE_READ_ONLY | VA_EXPORT_SURFACE_COMPOSED_LAYERS,
          &surface) != VA_STATUS_SUCCESS) {
    return;
  }
  const uint32_t objects = std::min<uint32_t>(surface.num_objects, 4);
  for (uint32_t i = 0; i < objects; i++) {
    objects_[i] = surface.objects[i].fd;
  }
  if (surface.num_layers != 1 || surface.layers[0].num_planes > 4) {
    return;
  }
  const auto& layer = surface.layers[0];
  picture_.fourcc = layer.drm_format;
  picture_.width = static_cast<uint32_t>(width_);
  picture_.height = static_cast<uint32_t>(height_);
  picture_.modifier = surface.objects[0].drm_format_modifier;
  for (uint32_t i = 0; i < layer.num_planes; i++) {
    picture_.fds[i] = objects_[layer.object_index[i]];
    picture_.offsets[i] = layer.offset[i];
    picture_.strides[i] = layer.pitch[i];
  }
  picture_.planes = layer.num_planes;
}

bool VaapiFrameBuffer::Read(webrtc::I420Buffer& i420) {
  const VADisplay display = surface_->display();
  VAImageFormat format = {};
  format.fourcc = VA_FOURCC_NV12;
  format.byte_order = VA_LSB_FIRST;
  format.bits_per_pixel = 12;
  VAImage image;
  if (vaSyncSurface(display, surface_->id()) != VA_STATUS_SUCCESS ||
      vaCreateImage(display, &format, coded_width_, coded_height_, &image) !=
          VA_STATUS_SUCCESS) {
    return false;
  }
  void* data = nullptr;
  const bool read =
      vaGetImage(display, surface_->id(), 0, 0, coded_width_, coded_height_,
                 image.image_id) == VA_STATUS_SUCCESS &&
      vaMapBuffer(display, image.buf, &data) == VA_STATUS_SUCCESS;
  if (read) {
    const uint8_t* bytes = static_cast<const uint8_t*>(data);
    const int luma = static_cast<int>(image.pitches[0]);
    const int chroma = static_cast<int>(image.pitches[1]);
    libyuv::NV12ToI420(
        bytes + image.offsets[0] + top_ * luma + left_, luma,
        bytes + image.offsets[1] + top_ / 2 * chroma + left_ / 2 * 2, chroma,
        i420.MutableDataY(), i420.StrideY(), i420.MutableDataU(),
        i420.StrideU(), i420.MutableDataV(), i420.StrideV(), width_, height_);
    vaUnmapBuffer(display, image.buf);
  }
  vaDestroyImage(display, image.image_id);
  return read;
}

webrtc::scoped_refptr<webrtc::I420BufferInterface> VaapiFrameBuffer::ToI420() {
  webrtc::scoped_refptr<webrtc::I420Buffer> i420 =
      webrtc::I420Buffer::Create(width_, height_);
  if (!Read(*i420)) {
    webrtc::I420Buffer::SetBlack(i420.get());
  }
  return i420;
}

}  // namespace livekit_ffi
