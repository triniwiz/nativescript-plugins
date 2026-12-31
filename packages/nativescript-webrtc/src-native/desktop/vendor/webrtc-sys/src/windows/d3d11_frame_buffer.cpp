#include "d3d11_frame_buffer.h"

#include <utility>

#include "third_party/libyuv/include/libyuv/convert.h"

namespace livekit_ffi {

using Microsoft::WRL::ComPtr;

namespace {

bool HasSize(ID3D11Texture2D* texture, UINT width, UINT height) {
  D3D11_TEXTURE2D_DESC desc;
  texture->GetDesc(&desc);
  return desc.Width == width && desc.Height == height;
}

D3D11_TEXTURE2D_DESC Nv12(UINT width, UINT height) {
  D3D11_TEXTURE2D_DESC desc = {};
  desc.Width = width;
  desc.Height = height;
  desc.MipLevels = 1;
  desc.ArraySize = 1;
  desc.Format = DXGI_FORMAT_NV12;
  desc.SampleDesc.Count = 1;
  return desc;
}

}  // namespace

D3D11PicturePool::D3D11PicturePool(ID3D11Device* device) : device_(device) {
  device_->GetImmediateContext(&context_);
}

ComPtr<ID3D11Texture2D> D3D11PicturePool::Take(UINT width, UINT height) {
  {
    std::lock_guard<std::mutex> lock(mutex_);
    while (!free_.empty()) {
      ComPtr<ID3D11Texture2D> texture = std::move(free_.back());
      free_.pop_back();
      if (HasSize(texture.Get(), width, height)) {
        return texture;
      }
    }
  }
  D3D11_TEXTURE2D_DESC desc = Nv12(width, height);
  desc.Usage = D3D11_USAGE_DEFAULT;
  desc.BindFlags = D3D11_BIND_RENDER_TARGET | D3D11_BIND_SHADER_RESOURCE;
  ComPtr<ID3D11Texture2D> texture;
  device_->CreateTexture2D(&desc, nullptr, &texture);
  return texture;
}

void D3D11PicturePool::Give(ComPtr<ID3D11Texture2D> texture) {
  std::lock_guard<std::mutex> lock(mutex_);
  free_.push_back(std::move(texture));
}

webrtc::scoped_refptr<webrtc::I420Buffer> D3D11PicturePool::Read(
    ID3D11Texture2D* texture) {
  D3D11_TEXTURE2D_DESC desc;
  texture->GetDesc(&desc);
  std::lock_guard<std::mutex> lock(staging_mutex_);
  if (!staging_ || !HasSize(staging_.Get(), desc.Width, desc.Height)) {
    D3D11_TEXTURE2D_DESC staging = Nv12(desc.Width, desc.Height);
    staging.Usage = D3D11_USAGE_STAGING;
    staging.CPUAccessFlags = D3D11_CPU_ACCESS_READ;
    if (FAILED(device_->CreateTexture2D(&staging, nullptr,
                                        staging_.ReleaseAndGetAddressOf()))) {
      return nullptr;
    }
  }
  context_->CopyResource(staging_.Get(), texture);
  D3D11_MAPPED_SUBRESOURCE mapped;
  if (FAILED(context_->Map(staging_.Get(), 0, D3D11_MAP_READ, 0, &mapped))) {
    return nullptr;
  }
  const int width = static_cast<int>(desc.Width);
  const int height = static_cast<int>(desc.Height);
  const int stride = static_cast<int>(mapped.RowPitch);
  const uint8_t* luma = static_cast<const uint8_t*>(mapped.pData);
  webrtc::scoped_refptr<webrtc::I420Buffer> i420 =
      webrtc::I420Buffer::Create(width, height);
  libyuv::NV12ToI420(luma, stride,
                     luma + static_cast<size_t>(stride) * desc.Height, stride,
                     i420->MutableDataY(), i420->StrideY(),
                     i420->MutableDataU(), i420->StrideU(),
                     i420->MutableDataV(), i420->StrideV(), width, height);
  context_->Unmap(staging_.Get(), 0);
  return i420;
}

D3D11FrameBuffer::D3D11FrameBuffer(std::shared_ptr<D3D11PicturePool> pool,
                                   ComPtr<ID3D11Texture2D> texture,
                                   int width,
                                   int height,
                                   bool bt709,
                                   bool full_range)
    : pool_(std::move(pool)),
      texture_(std::move(texture)),
      picture_{texture_.Get(), bt709, full_range},
      width_(width),
      height_(height) {}

D3D11FrameBuffer::~D3D11FrameBuffer() {
  pool_->Give(std::move(texture_));
}

webrtc::scoped_refptr<webrtc::I420BufferInterface> D3D11FrameBuffer::ToI420() {
  webrtc::scoped_refptr<webrtc::I420Buffer> i420 = pool_->Read(texture_.Get());
  if (!i420) {
    i420 = webrtc::I420Buffer::Create(width_, height_);
    webrtc::I420Buffer::SetBlack(i420.get());
  } else if (i420->width() != width_ || i420->height() != height_) {
    webrtc::scoped_refptr<webrtc::I420Buffer> cropped =
        webrtc::I420Buffer::Create(width_, height_);
    cropped->CropAndScaleFrom(*i420, 0, 0, width_, height_);
    return cropped;
  }
  return i420;
}

}  // namespace livekit_ffi
