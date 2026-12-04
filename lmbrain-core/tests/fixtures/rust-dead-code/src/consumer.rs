use super::pressure::{imported_target, unused_target};

pub(crate) fn qualified_call() -> u32 { super::pressure::qualified_target() }
pub(crate) fn imported_call() -> u32 { imported_target() }
