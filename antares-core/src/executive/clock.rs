#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Tick {
    value: u64,
}
impl Tick {
    pub const fn new(value: u64) -> Self {
        Self { value }
    }
    pub const fn value(&self) -> u64 {
        self.value
    }
    pub const fn next(self) -> Self {
        Self {
            value: self.value + 1,
        }
    }
}
