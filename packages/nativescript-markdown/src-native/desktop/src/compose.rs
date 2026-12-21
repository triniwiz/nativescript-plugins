//! The markdown composer for desktop views; offsets are UTF-16 units, as in JS strings.

use markdown_core::compose::{self, Diff};
use napi::bindgen_prelude::Int32Array;

#[napi(object)]
pub struct ComposerEdit {
    pub start: u32,
    pub end: u32,
    pub text: String,
    pub sel_start: u32,
    pub sel_end: u32,
}

#[napi]
pub struct MarkdownComposer {
    c: compose::Composer,
    units: Vec<u16>,
}

fn spans(c: &compose::Composer, d: Diff) -> Int32Array {
    let mid = &c.spans()[d.prefix * 4..(d.count - d.suffix) * 4];
    let mut v = Vec::with_capacity(5 + mid.len());
    v.extend_from_slice(&[
        d.count as i32,
        d.prefix as i32,
        d.suffix as i32,
        d.dirty.start as i32,
        d.dirty.end as i32,
    ]);
    v.extend_from_slice(mid);
    Int32Array::new(v)
}

#[napi]
impl MarkdownComposer {
    #[napi(constructor)]
    pub fn new() -> Self {
        MarkdownComposer {
            c: compose::Composer::default(),
            units: Vec::new(),
        }
    }

    /// Replaces the text. Returns `[count, prefix, suffix, dirtyStart, dirtyEnd]` followed by
    /// start, end, style, payload for spans `prefix..count - suffix`.
    #[napi]
    pub fn set(&mut self, text: String) -> Int32Array {
        let d = self.c.set_utf8(&text);
        spans(&self.c, d)
    }

    /// Replaces `start..oldEnd` with `text`, as `set` reports; null when the result is not
    /// `newLength` long, so the caller resends the whole text.
    #[napi]
    pub fn edit(
        &mut self,
        start: u32,
        old_end: u32,
        text: String,
        new_length: u32,
    ) -> Option<Int32Array> {
        self.units.clear();
        self.units.extend(text.encode_utf16());
        let d = self
            .c
            .edit_utf16(start as usize, old_end as usize, &self.units);
        (self.c.len_utf16() == new_length as usize).then(|| spans(&self.c, d))
    }

    /// Runs a `compose::cmd` command at the selection; null when it does not apply.
    #[napi]
    pub fn command(
        &self,
        sel_start: u32,
        sel_end: u32,
        command: u32,
        arg: Option<u32>,
        url: Option<String>,
    ) -> Option<ComposerEdit> {
        let ed = self.c.command_utf16(
            sel_start as usize,
            sel_end as usize,
            command,
            arg.unwrap_or(0),
            url.as_deref().unwrap_or(""),
        )?;
        Some(ComposerEdit {
            start: ed.start as u32,
            end: ed.end as u32,
            text: ed.text,
            sel_start: ed.sel_start as u32,
            sel_end: ed.sel_end as u32,
        })
    }

    #[napi(getter)]
    pub fn markdown(&self) -> String {
        self.c.source().to_string()
    }
}

impl Default for MarkdownComposer {
    fn default() -> Self {
        Self::new()
    }
}
