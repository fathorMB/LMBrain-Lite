pub(crate) fn qualified_target() -> u32 { 1 }
pub(crate) fn imported_target() -> u32 { 2 }
pub(crate) fn unused_target() -> u32 { 3 }
pub struct World;
impl World {
    pub fn qualified_target(&self) -> u32 { 4 }
    pub fn imported_target(&self) -> u32 { 5 }
}
