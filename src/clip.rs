//! Clipboard content is independent of where it is stored or how it was captured.
#[derive(Clone, Debug, PartialEq)]
pub enum Clip {
    Text(String),
    Png(Vec<u8>),
}
