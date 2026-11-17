use crate::packet::PacketError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CmdError {
    Packet(PacketError),
    WrongPacketType,
    MissingSecondaryHeader,
    DataFieldTooShort { needed: usize, available: usize },
    CrcMismatch { residue: u16 },
}
impl From<PacketError> for CmdError {
    fn from(err: PacketError) -> Self {
        CmdError::Packet(err)
    }
}
