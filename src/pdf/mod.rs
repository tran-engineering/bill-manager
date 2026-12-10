//! Typst-to-PDF compilation. Knows nothing about bills: give it Typst source
//! bytes, get PDF bytes back.

mod world;

pub use world::TypstWorld;
#[allow(unused_imports)]
pub use world::TypstError;
