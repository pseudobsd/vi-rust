//! The crate's `Result`: a boxed error, no `anyhow`.
//!
//! `anyhow` captures a `std::backtrace::Backtrace` in every error, and linking that on the PS5
//! target fails with undefined `_Unwind_GetCFA` and `_Unwind_FindEnclosingFunction` (the console's
//! runtime has no libunwind). Nothing here needs more than a boxed error.

pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync + 'static>>;
