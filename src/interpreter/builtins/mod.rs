use super::*;

mod math;
mod text;
mod types;

pub(super) use math::call_math_builtin;
pub(super) use text::call_text_builtin;
pub(super) use types::call_types_builtin;
