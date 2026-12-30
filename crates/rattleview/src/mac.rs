// The Mac build of this crate: its Rattle source (`lib.rt`), erased to Rust.
#[rustfmt::skip]
#[allow(clippy::empty_line_after_doc_comments, clippy::vec_init_then_push, clippy::implicit_saturating_sub)] // blanked marks, and plain code that is easy to prove
mod erased {
    include!(concat!(env!("OUT_DIR"), "/rattle/lib.rs"));
}
pub use erased::*;
