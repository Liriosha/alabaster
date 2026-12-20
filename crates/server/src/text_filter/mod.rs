mod config;
mod pool;
mod service;

use calcite_protocol::play::FilterMask;

pub use config::read;
pub use service::{PlayerFilter, TextFilter};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FilteredText {
    pub raw: String,
    pub mask: FilterMask,
}

impl FilteredText {
    pub fn pass_through(raw: String) -> FilteredText {
        FilteredText {
            raw,
            mask: FilterMask::PassThrough,
        }
    }

    pub fn fully_filtered(raw: String) -> FilteredText {
        FilteredText {
            raw,
            mask: FilterMask::FullyFiltered,
        }
    }

    pub fn filtered_or_empty(&self) -> String {
        self.mask.apply(&self.raw).unwrap_or_default()
    }

    pub fn is_filtered(&self) -> bool {
        !self.mask.is_empty()
    }
}
