use crate::{MdnBytes, MdnDocument};

fn leak(v: Vec<u8>) -> MdnBytes {
    let b = v.into_boxed_slice();
    let len = b.len();
    MdnBytes {
        data: Box::into_raw(b) as *const u8,
        len,
    }
}

/// UTF-8 text; kind 0 chat corpus, 1 one long code block, 2 emoji-heavy prose.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mdn_bench_corpus(seed: u64, bytes: usize, kind: i32) -> MdnBytes {
    let text = match kind {
        1 => {
            let mut s = String::from("Here you go:\n\n```rust\n");
            while s.len() < bytes {
                s.push_str("    let value = compute(&input, 42).expect(\"ok\");\n");
            }
            s.push_str("```\n");
            s
        }
        2 => {
            let mut s = String::new();
            while s.len() < bytes {
                s.push_str("Great question 🚀✅ — here's the plan 💡: ship it 🔥👍 ");
            }
            s
        }
        _ => markdown_core::corpus::generate(seed, bytes),
    };
    leak(text.into_bytes())
}

/// Byte end offset of each token of `corpus::tokens`, as little-endian u32s.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mdn_bench_tokens(text: *const u8, len: usize, seed: u64) -> MdnBytes {
    let s = unsafe { std::str::from_utf8_unchecked(std::slice::from_raw_parts(text, len)) };
    let base = s.as_ptr() as usize;
    let mut out = Vec::new();
    for t in markdown_core::corpus::tokens(s, seed) {
        out.extend_from_slice(&((t.as_ptr() as usize - base + t.len()) as u32).to_le_bytes());
    }
    leak(out)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mdn_bench_free(b: MdnBytes) {
    if !b.data.is_null() {
        drop(unsafe {
            Box::from_raw(std::ptr::slice_from_raw_parts_mut(b.data as *mut u8, b.len))
        });
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mdn_bench_noop(_doc: *mut MdnDocument) {}
