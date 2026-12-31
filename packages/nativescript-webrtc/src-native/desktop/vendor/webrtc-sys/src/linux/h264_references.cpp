#include "h264_references.h"

#include <algorithm>
#include <utility>

namespace livekit_ffi::h264 {

void References::Clear() {
  pictures_.clear();
  previous_ref_frame_num_ = 0;
  previous_frame_num_ = 0;
  previous_frame_num_offset_ = 0;
  previous_poc_msb_ = 0;
  previous_poc_lsb_ = 0;
}

template <typename Match>
void References::Drop(Match match) {
  pictures_.erase(std::remove_if(pictures_.begin(), pictures_.end(), match),
                  pictures_.end());
}

bool References::Start(const Sps& sps, const Slice& slice) {
  sps_ = sps;
  if (slice.idr) {
    Clear();
  } else {
    const int max = 1 << sps_.log2_max_frame_num;
    if (slice.frame_num != previous_ref_frame_num_ &&
        slice.frame_num != (previous_ref_frame_num_ + 1) % max) {
      FillGap(slice.frame_num);
    }
  }
  current_ = Picture();
  current_.frame_num = slice.frame_num;
  CountOrder(slice);
  NumberPictures(slice.frame_num);
  return slice.idr || slice.kind == SliceKind::kI ||
         std::any_of(pictures_.begin(), pictures_.end(),
                     [](const Picture& picture) { return picture.surface != nullptr; });
}

void References::FillGap(int frame_num) {
  const int max = 1 << sps_.log2_max_frame_num;
  const int limit = std::max(1, sps_.max_ref_frames);
  const int missing = (frame_num - previous_ref_frame_num_ - 1 + max) % max;
  int next = (frame_num - std::min(missing, limit) + max) % max;
  for (; next != frame_num; next = (next + 1) % max) {
    NumberPictures(next);
    Slide();
    Picture picture;
    picture.frame_num = next;
    pictures_.push_back(picture);
    if (next < previous_frame_num_) {
      previous_frame_num_offset_ += max;
    }
    previous_frame_num_ = next;
    previous_ref_frame_num_ = next;
  }
}

void References::CountOrder(const Slice& slice) {
  const int max_frame_num = 1 << sps_.log2_max_frame_num;
  if (sps_.poc_type == 0) {
    const int max_lsb = 1 << sps_.log2_max_poc_lsb;
    poc_msb_ = previous_poc_msb_;
    if (slice.poc_lsb < previous_poc_lsb_ &&
        previous_poc_lsb_ - slice.poc_lsb >= max_lsb / 2) {
      poc_msb_ += max_lsb;
    } else if (slice.poc_lsb > previous_poc_lsb_ &&
               slice.poc_lsb - previous_poc_lsb_ > max_lsb / 2) {
      poc_msb_ -= max_lsb;
    }
    current_.top = poc_msb_ + slice.poc_lsb;
    current_.bottom = current_.top + slice.delta_poc_bottom;
    return;
  }

  frame_num_offset_ = slice.idr ? 0 : previous_frame_num_offset_;
  if (!slice.idr && previous_frame_num_ > slice.frame_num) {
    frame_num_offset_ += max_frame_num;
  }
  const int count = frame_num_offset_ + slice.frame_num;
  if (sps_.poc_type == 2) {
    current_.top = slice.idr ? 0 : 2 * count - (slice.ref_idc ? 0 : 1);
    current_.bottom = current_.top;
    return;
  }

  const int cycle = static_cast<int>(sps_.offsets_for_ref_frame.size());
  int number = cycle ? count : 0;
  if (!slice.ref_idc && number > 0) {
    number--;
  }
  int expected = 0;
  if (number > 0) {
    int sum = 0;
    for (int offset : sps_.offsets_for_ref_frame) {
      sum += offset;
    }
    expected = (number - 1) / cycle * sum;
    for (int i = 0; i <= (number - 1) % cycle; i++) {
      expected += sps_.offsets_for_ref_frame[i];
    }
  }
  if (!slice.ref_idc) {
    expected += sps_.offset_for_non_ref_pic;
  }
  current_.top = expected + slice.delta_poc[0];
  current_.bottom = current_.top + sps_.offset_for_top_to_bottom_field +
                    slice.delta_poc[1];
}

void References::NumberPictures(int frame_num) {
  const int max = 1 << sps_.log2_max_frame_num;
  for (Picture& picture : pictures_) {
    if (picture.long_term) {
      picture.pic_num = picture.long_term_idx;
    } else {
      picture.pic_num = picture.frame_num > frame_num ? picture.frame_num - max
                                                      : picture.frame_num;
    }
  }
}

std::vector<std::optional<Picture>> References::List(const Slice& slice) const {
  std::vector<Picture> sorted = pictures_;
  std::sort(sorted.begin(), sorted.end(),
            [](const Picture& a, const Picture& b) {
              if (a.long_term != b.long_term) {
                return b.long_term;
              }
              return a.long_term ? a.pic_num < b.pic_num
                                 : a.pic_num > b.pic_num;
            });
  std::vector<std::optional<Picture>> list(sorted.begin(), sorted.end());
  list.resize(slice.ref_count);

  const int max = 1 << sps_.log2_max_frame_num;
  int predicted = slice.frame_num;
  size_t index = 0;
  for (const RefListChange& change : slice.ref_changes) {
    if (index >= list.size()) {
      break;
    }
    const bool long_term = change.kind == 2;
    int number = static_cast<int>(change.value);
    if (!long_term) {
      const int difference = number + 1;
      predicted += change.kind == 0 ? -difference : difference;
      if (predicted < 0) {
        predicted += max;
      } else if (predicted >= max) {
        predicted -= max;
      }
      number = predicted > slice.frame_num ? predicted - max : predicted;
    }
    const auto same = [&](const Picture& picture) {
      return picture.long_term == long_term && picture.pic_num == number;
    };
    const auto found = std::find_if(pictures_.begin(), pictures_.end(), same);
    std::optional<Picture> wanted;
    if (found != pictures_.end()) {
      wanted = *found;
    }
    list.insert(list.begin() + index, wanted);
    index++;
    size_t to = index;
    for (size_t from = index; from < list.size(); from++) {
      if (!list[from] || !same(*list[from])) {
        list[to++] = list[from];
      }
    }
    list.resize(slice.ref_count);
  }
  return list;
}

void References::Slide() {
  if (static_cast<int>(pictures_.size()) < std::max(1, sps_.max_ref_frames)) {
    return;
  }
  auto oldest = pictures_.end();
  for (auto it = pictures_.begin(); it != pictures_.end(); ++it) {
    if (!it->long_term &&
        (oldest == pictures_.end() || it->pic_num < oldest->pic_num)) {
      oldest = it;
    }
  }
  pictures_.erase(oldest == pictures_.end() ? pictures_.begin() : oldest);
}

void References::Mark(const Slice& slice) {
  for (const RefMarking& marking : slice.markings) {
    const int number = slice.frame_num - marking.difference_of_pic_nums;
    const auto is_short = [number](const Picture& picture) {
      return !picture.long_term && picture.pic_num == number;
    };
    const auto has_index = [&marking](const Picture& picture) {
      return picture.long_term &&
             picture.long_term_idx == marking.long_term_frame_idx;
    };
    switch (marking.operation) {
      case 1:
        Drop(is_short);
        break;
      case 2:
        Drop([&marking](const Picture& picture) {
          return picture.long_term &&
                 picture.pic_num == marking.long_term_pic_num;
        });
        break;
      case 3: {
        Drop(has_index);
        const auto found =
            std::find_if(pictures_.begin(), pictures_.end(), is_short);
        if (found != pictures_.end()) {
          found->long_term = true;
          found->long_term_idx = marking.long_term_frame_idx;
          found->pic_num = marking.long_term_frame_idx;
        }
        break;
      }
      case 4:
        Drop([&marking](const Picture& picture) {
          return picture.long_term &&
                 picture.long_term_idx > marking.max_long_term_frame_idx;
        });
        break;
      case 5: {
        pictures_.clear();
        const int base = std::min(current_.top, current_.bottom);
        current_.top -= base;
        current_.bottom -= base;
        current_.frame_num = 0;
        poc_msb_ = 0;
        frame_num_offset_ = 0;
        break;
      }
      case 6:
        Drop(has_index);
        current_.long_term = true;
        current_.long_term_idx = marking.long_term_frame_idx;
        break;
    }
  }
}

void References::Finish(const Slice& slice, std::shared_ptr<void> surface) {
  current_.surface = std::move(surface);
  const bool reset =
      std::any_of(slice.markings.begin(), slice.markings.end(),
                  [](const RefMarking& marking) { return marking.operation == 5; });
  if (slice.ref_idc) {
    if (slice.idr) {
      current_.long_term = slice.long_term_reference;
    } else if (slice.adaptive_marking) {
      Mark(slice);
      while (static_cast<int>(pictures_.size()) >=
             std::max(1, sps_.max_ref_frames)) {
        Slide();
      }
    } else {
      Slide();
    }
    pictures_.push_back(current_);
    previous_ref_frame_num_ = current_.frame_num;
    previous_poc_msb_ = poc_msb_;
    previous_poc_lsb_ = reset ? current_.top : slice.poc_lsb;
  }
  previous_frame_num_ = current_.frame_num;
  previous_frame_num_offset_ = frame_num_offset_;
}

}  // namespace livekit_ffi::h264
