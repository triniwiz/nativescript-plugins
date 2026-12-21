pub mod autolink;
pub mod compose;
pub mod corpus;
pub mod document;
pub mod encode;
pub mod fence;
pub mod highlight;
pub mod math;
pub mod items;
pub mod model;
pub mod para;
pub mod reader;
pub mod repair;
pub mod schema;
pub mod social;
pub mod text;
pub mod walk;

pub use document::{Document, Options};
pub use encode::TextEncoding;
pub use walk::Extensions;

/// Every block's content for `text`, parsed in one pass.
pub fn contents(text: &str, extensions: Extensions) -> Vec<model::Content> {
    let refs = walk::RefMap::default();
    let ctx = walk::WalkCtx {
        refs: &refs,
        ext: extensions,
        skip_table_head: false,
    };
    walk::walk(text, &ctx, walk::Want::All)
        .contents
        .into_iter()
        .map(|(_, c)| c)
        .collect()
}
