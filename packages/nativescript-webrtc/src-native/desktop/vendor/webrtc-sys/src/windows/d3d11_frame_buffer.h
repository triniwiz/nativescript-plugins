#pragma once

#include <windows.h>

#include <d3d11.h>
#include <wrl/client.h>

#include <memory>
#include <mutex>
#include <vector>

#include "api/scoped_refptr.h"
#include "api/video/i420_buffer.h"
#include "api/video/video_frame_buffer.h"

namespace livekit_ffi {

struct D3D11Picture {
  void* texture;
  bool bt709;
  bool full_range;
};

class D3D11PicturePool {
 public:
  explicit D3D11PicturePool(ID3D11Device* device);

  Microsoft::WRL::ComPtr<ID3D11Texture2D> Take(UINT width, UINT height);
  void Give(Microsoft::WRL::ComPtr<ID3D11Texture2D> texture);
  webrtc::scoped_refptr<webrtc::I420Buffer> Read(ID3D11Texture2D* texture);

 private:
  Microsoft::WRL::ComPtr<ID3D11Device> device_;
  Microsoft::WRL::ComPtr<ID3D11DeviceContext> context_;
  std::mutex mutex_;
  std::vector<Microsoft::WRL::ComPtr<ID3D11Texture2D>> free_;
  std::mutex staging_mutex_;
  Microsoft::WRL::ComPtr<ID3D11Texture2D> staging_;
};

class D3D11FrameBuffer : public webrtc::VideoFrameBuffer {
 public:
  D3D11FrameBuffer(std::shared_ptr<D3D11PicturePool> pool,
                   Microsoft::WRL::ComPtr<ID3D11Texture2D> texture,
                   int width,
                   int height,
                   bool bt709,
                   bool full_range);
  ~D3D11FrameBuffer() override;

  Type type() const override { return Type::kNative; }
  int width() const override { return width_; }
  int height() const override { return height_; }
  webrtc::scoped_refptr<webrtc::I420BufferInterface> ToI420() override;

  D3D11Picture* picture() { return &picture_; }

 private:
  std::shared_ptr<D3D11PicturePool> pool_;
  Microsoft::WRL::ComPtr<ID3D11Texture2D> texture_;
  D3D11Picture picture_;
  int width_;
  int height_;
};

}  // namespace livekit_ffi
