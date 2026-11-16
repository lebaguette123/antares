#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PacketError {
    InvalidApid(u16),
    InvalidSequenceCount(u16),
    InvalidVersion(u8),
    BufferTooShort { needed: usize, available: usize },
    LengthMismatch { expected: usize, actual: usize },
}
impl core::fmt::Display for PacketError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            PacketError::InvalidApid(value) => write!(f, "invalid APID value: {}", value),
            PacketError::InvalidSequenceCount(value) => {
                write!(f, "invalid sequence count value: {}", value)
            }
            PacketError::InvalidVersion(value) => write!(f, "invalid version value: {}", value),
            PacketError::BufferTooShort { needed, available } => write!(
                f,
                "buffer too short: needed {}, available {}",
                needed, available
            ),
            PacketError::LengthMismatch { expected, actual } => write!(
                f,
                "length mismatch: expected {}, available {}",
                expected, actual
            ),
        }
    }
}
impl core::error::Error for PacketError {}
