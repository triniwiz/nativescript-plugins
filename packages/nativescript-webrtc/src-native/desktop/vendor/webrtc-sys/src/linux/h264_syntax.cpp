#include "h264_syntax.h"

#include <utility>

namespace livekit_ffi::h264 {

namespace {

constexpr std::array<uint8_t, 16> kDefaultIntra4x4 = {
    6, 13, 13, 20, 20, 20, 28, 28, 28, 28, 32, 32, 32, 37, 37, 42};
constexpr std::array<uint8_t, 16> kDefaultInter4x4 = {
    10, 14, 14, 20, 20, 20, 24, 24, 24, 24, 27, 27, 27, 30, 30, 34};
constexpr std::array<uint8_t, 64> kDefaultIntra8x8 = {
    6,  10, 10, 13, 11, 13, 16, 16, 16, 16, 18, 18, 18, 18, 18, 23,
    23, 23, 23, 23, 23, 25, 25, 25, 25, 25, 25, 25, 27, 27, 27, 27,
    27, 27, 27, 27, 29, 29, 29, 29, 29, 29, 29, 31, 31, 31, 31, 31,
    31, 33, 33, 33, 33, 33, 36, 36, 36, 36, 38, 38, 38, 40, 40, 42};
constexpr std::array<uint8_t, 64> kDefaultInter8x8 = {
    9,  13, 13, 15, 13, 15, 17, 17, 17, 17, 19, 19, 19, 19, 19, 21,
    21, 21, 21, 21, 21, 22, 22, 22, 22, 22, 22, 22, 24, 24, 24, 24,
    24, 24, 24, 24, 25, 25, 25, 25, 25, 25, 25, 27, 27, 27, 27, 27,
    27, 28, 28, 28, 28, 28, 30, 30, 30, 30, 32, 32, 32, 33, 33, 35};

class Bits {
 public:
  explicit Bits(const Nal& nal) {
    bytes_.reserve(nal.size);
    int zeros = 0;
    for (size_t i = 0; i < nal.size; i++) {
      if (zeros >= 2 && nal.data[i] == 3) {
        zeros = 0;
        continue;
      }
      zeros = nal.data[i] == 0 ? zeros + 1 : 0;
      bytes_.push_back(nal.data[i]);
    }
    position_ = 8;
  }

  bool ok() const { return ok_; }
  size_t position() const { return position_; }

  uint32_t Read(int count) {
    uint32_t value = 0;
    for (int i = 0; i < count; i++) {
      const size_t byte = position_ >> 3;
      if (byte >= bytes_.size()) {
        ok_ = false;
        return 0;
      }
      value = value << 1 | ((bytes_[byte] >> (7 - (position_ & 7))) & 1);
      position_++;
    }
    return value;
  }

  bool Flag() { return Read(1) != 0; }

  uint32_t Unsigned() {
    int zeros = 0;
    while (ok_ && !Flag()) {
      if (++zeros > 31) {
        ok_ = false;
        return 0;
      }
    }
    return zeros ? (1u << zeros) - 1 + Read(zeros) : 0;
  }

  uint32_t Unsigned(uint32_t max) {
    const uint32_t value = Unsigned();
    if (value > max) {
      ok_ = false;
      return 0;
    }
    return value;
  }

  int Signed() {
    const uint32_t value = Unsigned();
    const int half = static_cast<int>((value + 1ull) / 2);
    return value & 1 ? half : -half;
  }

  bool MoreData() const {
    size_t last = bytes_.size();
    while (last > 0 && bytes_[last - 1] == 0) {
      last--;
    }
    if (last == 0) {
      return false;
    }
    int trailing = 0;
    while (!((bytes_[last - 1] >> trailing) & 1)) {
      trailing++;
    }
    return position_ < last * 8 - trailing - 1;
  }

 private:
  std::vector<uint8_t> bytes_;
  size_t position_ = 0;
  bool ok_ = true;
};

template <size_t N>
void ReadScalingList(Bits& bits,
                     std::array<uint8_t, N>& list,
                     const std::array<uint8_t, N>& standard) {
  int last = 8;
  int next = 8;
  for (size_t i = 0; i < N; i++) {
    if (next != 0) {
      next = (last + bits.Signed() + 256) % 256;
      if (i == 0 && next == 0) {
        list = standard;
        return;
      }
    }
    list[i] = static_cast<uint8_t>(next == 0 ? last : next);
    last = list[i];
  }
}

void ReadScalingLists(Bits& bits,
                      ScalingLists& lists,
                      const ScalingLists& fallback,
                      int large_count) {
  for (int i = 0; i < 6 + large_count; i++) {
    const bool present = bits.Flag();
    if (i < 6) {
      const auto& standard = i < 3 ? kDefaultIntra4x4 : kDefaultInter4x4;
      if (present) {
        ReadScalingList(bits, lists.small[i], standard);
      } else {
        lists.small[i] = i % 3 ? lists.small[i - 1] : fallback.small[i];
      }
    } else {
      const int n = i - 6;
      const auto& standard = n % 2 ? kDefaultInter8x8 : kDefaultIntra8x8;
      if (present) {
        ReadScalingList(bits, lists.large[n], standard);
      } else {
        lists.large[n] = n > 1 ? lists.large[n - 2] : fallback.large[n];
      }
    }
  }
}

ScalingLists Flat() {
  ScalingLists lists;
  for (auto& list : lists.small) {
    list.fill(16);
  }
  for (auto& list : lists.large) {
    list.fill(16);
  }
  return lists;
}

ScalingLists Standard() {
  ScalingLists lists;
  for (int i = 0; i < 6; i++) {
    lists.small[i] = i < 3 ? kDefaultIntra4x4 : kDefaultInter4x4;
    lists.large[i] = i % 2 ? kDefaultInter8x8 : kDefaultIntra8x8;
  }
  return lists;
}

bool HasChromaInfo(int profile) {
  switch (profile) {
    case 100:
    case 110:
    case 122:
    case 244:
    case 44:
    case 83:
    case 86:
    case 118:
    case 128:
    case 138:
    case 139:
    case 134:
    case 135:
      return true;
    default:
      return false;
  }
}

void ReadVui(Bits& bits, Sps& sps) {
  if (bits.Flag() && bits.Read(8) == 255) {
    bits.Read(32);
  }
  if (bits.Flag()) {
    bits.Flag();
  }
  if (bits.Flag()) {
    bits.Read(3);
    sps.full_range = bits.Flag();
    if (bits.Flag()) {
      bits.Read(16);
      sps.matrix = static_cast<int>(bits.Read(8));
    }
  }
}

}  // namespace

std::vector<Nal> SplitNals(const uint8_t* data, size_t size) {
  std::vector<Nal> nals;
  size_t start = 0;
  bool open = false;
  auto close = [&](size_t end) {
    while (end > start && data[end - 1] == 0) {
      end--;
    }
    if (open && end > start) {
      nals.push_back({data + start, end - start});
    }
  };
  for (size_t i = 0; i + 3 <= size;) {
    if (data[i + 2] > 1) {
      i += 3;
    } else if (data[i] == 0 && data[i + 1] == 0 && data[i + 2] == 1) {
      close(i);
      i += 3;
      start = i;
      open = true;
    } else {
      i++;
    }
  }
  close(size);
  return nals;
}

bool ParameterSets::AddSps(const Nal& nal) {
  Bits bits(nal);
  Sps sps;
  sps.profile = static_cast<int>(bits.Read(8));
  const uint32_t constraints = bits.Read(8);
  sps.constraint_set3 = constraints & 0x10;
  sps.level = static_cast<int>(bits.Read(8));
  const int id = static_cast<int>(bits.Unsigned(31));
  sps.scaling = Flat();
  if (HasChromaInfo(sps.profile)) {
    const uint32_t chroma = bits.Unsigned(3);
    if (chroma != 1 || bits.Unsigned() != 0 || bits.Unsigned() != 0) {
      return false;
    }
    bits.Flag();
    sps.has_scaling = bits.Flag();
    if (sps.has_scaling) {
      ReadScalingLists(bits, sps.scaling, Standard(), 2);
    }
  }
  sps.log2_max_frame_num = static_cast<int>(bits.Unsigned(12)) + 4;
  sps.poc_type = static_cast<int>(bits.Unsigned(2));
  if (sps.poc_type == 0) {
    sps.log2_max_poc_lsb = static_cast<int>(bits.Unsigned(12)) + 4;
  } else if (sps.poc_type == 1) {
    sps.delta_pic_order_always_zero = bits.Flag();
    sps.offset_for_non_ref_pic = bits.Signed();
    sps.offset_for_top_to_bottom_field = bits.Signed();
    const uint32_t count = bits.Unsigned(255);
    for (uint32_t i = 0; i < count && bits.ok(); i++) {
      sps.offsets_for_ref_frame.push_back(bits.Signed());
    }
  }
  sps.max_ref_frames = static_cast<int>(bits.Unsigned(16));
  sps.gaps_in_frame_num_allowed = bits.Flag();
  sps.width_in_mbs = static_cast<int>(bits.Unsigned(1023)) + 1;
  sps.height_in_mbs = static_cast<int>(bits.Unsigned(1023)) + 1;
  if (!bits.Flag()) {
    return false;
  }
  sps.direct_8x8_inference = bits.Flag();
  if (bits.Flag()) {
    sps.crop_left = static_cast<int>(bits.Unsigned(8192)) * 2;
    sps.crop_right = static_cast<int>(bits.Unsigned(8192)) * 2;
    sps.crop_top = static_cast<int>(bits.Unsigned(8192)) * 2;
    sps.crop_bottom = static_cast<int>(bits.Unsigned(8192)) * 2;
  }
  if (bits.Flag()) {
    ReadVui(bits, sps);
  }
  if (!bits.ok() || sps.width() <= 0 || sps.height() <= 0) {
    return false;
  }
  sps_[id] = std::move(sps);
  return true;
}

bool ParameterSets::AddPps(const Nal& nal) {
  Bits bits(nal);
  Pps pps;
  const int id = static_cast<int>(bits.Unsigned(255));
  pps.sps_id = static_cast<int>(bits.Unsigned(31));
  const Sps* active = sps(pps.sps_id);
  if (!active) {
    return false;
  }
  pps.cabac = bits.Flag();
  pps.bottom_field_pic_order = bits.Flag();
  if (bits.Unsigned() != 0) {
    return false;
  }
  pps.ref_count = static_cast<int>(bits.Unsigned(31)) + 1;
  bits.Unsigned(31);
  pps.weighted_pred = bits.Flag();
  pps.weighted_bipred = static_cast<int>(bits.Read(2));
  pps.init_qp = 26 + bits.Signed();
  pps.init_qs = 26 + bits.Signed();
  pps.chroma_qp_offset = bits.Signed();
  pps.second_chroma_qp_offset = pps.chroma_qp_offset;
  pps.deblocking_control = bits.Flag();
  pps.constrained_intra_pred = bits.Flag();
  pps.redundant_pic_cnt = bits.Flag();
  pps.scaling = active->scaling;
  if (bits.MoreData()) {
    pps.transform_8x8 = bits.Flag();
    if (bits.Flag()) {
      const ScalingLists fallback =
          active->has_scaling ? active->scaling : Standard();
      ReadScalingLists(bits, pps.scaling, fallback, pps.transform_8x8 ? 2 : 0);
    }
    pps.second_chroma_qp_offset = bits.Signed();
  }
  if (!bits.ok()) {
    return false;
  }
  pps_[id] = std::move(pps);
  return true;
}

const Pps* ParameterSets::pps(int id) const {
  const auto found = pps_.find(id);
  return found == pps_.end() ? nullptr : &found->second;
}

const Sps* ParameterSets::sps(int id) const {
  const auto found = sps_.find(id);
  return found == sps_.end() ? nullptr : &found->second;
}

std::optional<Slice> ParameterSets::ParseSlice(const Nal& nal) const {
  Bits bits(nal);
  Slice slice;
  slice.idr = nal.type() == 5;
  slice.ref_idc = nal.ref_idc();
  slice.first_mb = static_cast<int>(bits.Unsigned());
  const uint32_t kind = bits.Unsigned(9) % 5;
  if (kind > 2) {
    return std::nullopt;
  }
  slice.kind = static_cast<SliceKind>(kind);
  slice.pps_id = static_cast<int>(bits.Unsigned(255));
  const Pps* pps = this->pps(slice.pps_id);
  const Sps* sps = pps ? this->sps(pps->sps_id) : nullptr;
  if (!sps || slice.kind == SliceKind::kB) {
    return std::nullopt;
  }
  slice.frame_num = static_cast<int>(bits.Read(sps->log2_max_frame_num));
  if (slice.idr) {
    slice.idr_pic_id = static_cast<int>(bits.Unsigned(65535));
  }
  if (sps->poc_type == 0) {
    slice.poc_lsb = static_cast<int>(bits.Read(sps->log2_max_poc_lsb));
    if (pps->bottom_field_pic_order) {
      slice.delta_poc_bottom = bits.Signed();
    }
  } else if (sps->poc_type == 1 && !sps->delta_pic_order_always_zero) {
    slice.delta_poc[0] = bits.Signed();
    if (pps->bottom_field_pic_order) {
      slice.delta_poc[1] = bits.Signed();
    }
  }
  if (pps->redundant_pic_cnt) {
    slice.redundant_pic_cnt = static_cast<int>(bits.Unsigned(127));
  }
  if (slice.kind == SliceKind::kP) {
    slice.ref_count = pps->ref_count;
    if (bits.Flag()) {
      slice.ref_count = static_cast<int>(bits.Unsigned(31)) + 1;
    }
    if (bits.Flag()) {
      while (bits.ok()) {
        const int change = static_cast<int>(bits.Unsigned(3));
        if (change == 3) {
          break;
        }
        slice.ref_changes.push_back({change, bits.Unsigned()});
      }
    }
    if (pps->weighted_pred) {
      slice.luma_log2_weight_denom = static_cast<int>(bits.Unsigned(7));
      slice.chroma_log2_weight_denom = static_cast<int>(bits.Unsigned(7));
      for (int i = 0; i < slice.ref_count && bits.ok(); i++) {
        PredWeight weight;
        weight.luma_weight = 1 << slice.luma_log2_weight_denom;
        weight.chroma_weight.fill(1 << slice.chroma_log2_weight_denom);
        weight.luma_present = bits.Flag();
        if (weight.luma_present) {
          weight.luma_weight = bits.Signed();
          weight.luma_offset = bits.Signed();
        }
        weight.chroma_present = bits.Flag();
        if (weight.chroma_present) {
          for (int plane = 0; plane < 2; plane++) {
            weight.chroma_weight[plane] = bits.Signed();
            weight.chroma_offset[plane] = bits.Signed();
          }
        }
        slice.weights.push_back(weight);
      }
    }
  }
  if (slice.ref_idc) {
    if (slice.idr) {
      bits.Flag();
      slice.long_term_reference = bits.Flag();
    } else if (bits.Flag()) {
      slice.adaptive_marking = true;
      while (bits.ok()) {
        RefMarking marking = {static_cast<int>(bits.Unsigned(6))};
        if (marking.operation == 0) {
          break;
        }
        if (marking.operation == 1 || marking.operation == 3) {
          marking.difference_of_pic_nums = static_cast<int>(bits.Unsigned()) + 1;
        }
        if (marking.operation == 2) {
          marking.long_term_pic_num = static_cast<int>(bits.Unsigned());
        }
        if (marking.operation == 3 || marking.operation == 6) {
          marking.long_term_frame_idx = static_cast<int>(bits.Unsigned());
        }
        if (marking.operation == 4) {
          marking.max_long_term_frame_idx = static_cast<int>(bits.Unsigned()) - 1;
        }
        slice.markings.push_back(marking);
      }
    }
  }
  if (pps->cabac && slice.kind != SliceKind::kI) {
    slice.cabac_init_idc = static_cast<int>(bits.Unsigned(2));
  }
  slice.qp_delta = bits.Signed();
  if (pps->deblocking_control) {
    slice.disable_deblocking = static_cast<int>(bits.Unsigned(2));
    if (slice.disable_deblocking != 1) {
      slice.alpha_offset_div2 = bits.Signed();
      slice.beta_offset_div2 = bits.Signed();
    }
  }
  slice.data_bit_offset = bits.position();
  if (!bits.ok()) {
    return std::nullopt;
  }
  return slice;
}

}  // namespace livekit_ffi::h264
