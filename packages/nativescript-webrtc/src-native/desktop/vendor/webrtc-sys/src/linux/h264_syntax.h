#pragma once

#include <array>
#include <cstddef>
#include <cstdint>
#include <map>
#include <optional>
#include <vector>

namespace livekit_ffi::h264 {

struct ScalingLists {
  std::array<std::array<uint8_t, 16>, 6> small;
  std::array<std::array<uint8_t, 64>, 6> large;
};

struct Sps {
  int profile = 0;
  int level = 0;
  bool constraint_set3 = false;
  int log2_max_frame_num = 4;
  int poc_type = 0;
  int log2_max_poc_lsb = 4;
  bool delta_pic_order_always_zero = false;
  int offset_for_non_ref_pic = 0;
  int offset_for_top_to_bottom_field = 0;
  std::vector<int> offsets_for_ref_frame;
  int max_ref_frames = 0;
  bool gaps_in_frame_num_allowed = false;
  int width_in_mbs = 0;
  int height_in_mbs = 0;
  bool direct_8x8_inference = false;
  int crop_left = 0;
  int crop_right = 0;
  int crop_top = 0;
  int crop_bottom = 0;
  bool full_range = false;
  int matrix = 2;
  bool has_scaling = false;
  ScalingLists scaling;

  int width() const { return width_in_mbs * 16 - crop_left - crop_right; }
  int height() const { return height_in_mbs * 16 - crop_top - crop_bottom; }
};

struct Pps {
  int sps_id = 0;
  bool cabac = false;
  bool bottom_field_pic_order = false;
  int ref_count = 1;
  bool weighted_pred = false;
  int weighted_bipred = 0;
  int init_qp = 26;
  int init_qs = 26;
  int chroma_qp_offset = 0;
  int second_chroma_qp_offset = 0;
  bool deblocking_control = false;
  bool constrained_intra_pred = false;
  bool redundant_pic_cnt = false;
  bool transform_8x8 = false;
  ScalingLists scaling;
};

enum class SliceKind { kP = 0, kB = 1, kI = 2 };

struct RefListChange {
  int kind;
  uint32_t value;
};

struct RefMarking {
  int operation;
  int difference_of_pic_nums = 0;
  int long_term_pic_num = 0;
  int long_term_frame_idx = 0;
  int max_long_term_frame_idx = 0;
};

struct PredWeight {
  bool luma_present = false;
  int luma_weight = 0;
  int luma_offset = 0;
  bool chroma_present = false;
  std::array<int, 2> chroma_weight = {};
  std::array<int, 2> chroma_offset = {};
};

struct Slice {
  bool idr = false;
  int ref_idc = 0;
  int first_mb = 0;
  SliceKind kind = SliceKind::kI;
  int pps_id = 0;
  int frame_num = 0;
  int idr_pic_id = 0;
  int poc_lsb = 0;
  int delta_poc_bottom = 0;
  std::array<int, 2> delta_poc = {};
  int redundant_pic_cnt = 0;
  int ref_count = 0;
  std::vector<RefListChange> ref_changes;
  int luma_log2_weight_denom = 0;
  int chroma_log2_weight_denom = 0;
  std::vector<PredWeight> weights;
  bool long_term_reference = false;
  bool adaptive_marking = false;
  std::vector<RefMarking> markings;
  int cabac_init_idc = 0;
  int qp_delta = 0;
  int disable_deblocking = 0;
  int alpha_offset_div2 = 0;
  int beta_offset_div2 = 0;
  size_t data_bit_offset = 0;
};

struct Nal {
  const uint8_t* data;
  size_t size;

  int type() const { return data[0] & 0x1f; }
  int ref_idc() const { return (data[0] >> 5) & 3; }
};

std::vector<Nal> SplitNals(const uint8_t* data, size_t size);

class ParameterSets {
 public:
  bool AddSps(const Nal& nal);
  bool AddPps(const Nal& nal);

  const Pps* pps(int id) const;
  const Sps* sps(int id) const;

  std::optional<Slice> ParseSlice(const Nal& nal) const;

 private:
  std::map<int, Sps> sps_;
  std::map<int, Pps> pps_;
};

}  // namespace livekit_ffi::h264
