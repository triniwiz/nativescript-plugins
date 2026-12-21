pub use crate::schema::{container, container_flags, kind, leaf_flags, style};
use smallvec::SmallVec;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Container {
    pub kind: u8,
    pub flags: u8,
    pub depth: u16,
    pub number: u32,
}

pub type Containers = SmallVec<[Container; 4]>;

#[derive(Clone, Debug)]
pub struct LeafDesc {
    pub kind: u8,
    pub level: u8,
    pub flags: u16,
    pub containers: Containers,
    pub start: usize,
    pub end: usize,
    pub lines: u32,
    pub hash: u64,
}

impl LeafDesc {
    pub(crate) fn same_shape(&self, other: &LeafDesc) -> bool {
        self.kind == other.kind
            && self.level == other.level
            && self.flags == other.flags
            && self.containers == other.containers
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Run {
    pub start: u32,
    pub end: u32,
    pub style: u32,
    pub payload: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinkTarget {
    pub url: String,
    pub title: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cell {
    pub row: u32,
    pub col: u32,
    pub start: u32,
    pub end: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Table {
    pub aligns: Vec<u8>,
    pub head_rows: u32,
    pub rows: u32,
    pub cells: Vec<Cell>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Content {
    pub text: String,
    /// Byte offsets, sorted; unstyled text has no run.
    pub runs: Vec<Run>,
    pub links: Vec<LinkTarget>,
    pub lang: Option<String>,
    pub table: Option<Table>,
}
