#pragma once

#include <memory>
#include <optional>
#include <vector>

#include "h264_syntax.h"

namespace livekit_ffi::h264 {

struct Picture {
  int frame_num = 0;
  int pic_num = 0;
  int top = 0;
  int bottom = 0;
  bool long_term = false;
  int long_term_idx = 0;
  std::shared_ptr<void> surface;
};

class References {
 public:
  bool Start(const Sps& sps, const Slice& slice);
  void Finish(const Slice& slice, std::shared_ptr<void> surface);
  void Clear();

  const Picture& current() const { return current_; }
  const std::vector<Picture>& pictures() const { return pictures_; }
  std::vector<std::optional<Picture>> List(const Slice& slice) const;

 private:
  void CountOrder(const Slice& slice);
  void FillGap(int frame_num);
  void NumberPictures(int frame_num);
  void Slide();
  void Mark(const Slice& slice);
  template <typename Match>
  void Drop(Match match);

  Sps sps_;
  Picture current_;
  std::vector<Picture> pictures_;
  int previous_ref_frame_num_ = 0;
  int previous_frame_num_ = 0;
  int previous_frame_num_offset_ = 0;
  int frame_num_offset_ = 0;
  int previous_poc_msb_ = 0;
  int previous_poc_lsb_ = 0;
  int poc_msb_ = 0;
};

}  // namespace livekit_ffi::h264
