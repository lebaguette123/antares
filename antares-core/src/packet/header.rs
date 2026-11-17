use crate::packet::error::PacketError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Apid {
    value: u16,
}
impl Apid {
    pub fn new(value: u16) -> Result<Self, PacketError> {
        if value > 0x07FF {
            return Err(PacketError::InvalidApid(value));
        }
        Ok(Self { value })
    }
    pub fn value(&self) -> u16 {
        self.value
    }
}
impl TryFrom<u16> for Apid {
    type Error = PacketError;

    fn try_from(value: u16) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PacketType {
    Telemetry = 0b00,
    Telecommand = 0b01,
}
impl PacketType {
    pub fn from_bit(state: bool) -> Self {
        match state {
            true => PacketType::Telecommand,
            false => PacketType::Telemetry,
        }
    }

    pub fn to_bits(self) -> u8 {
        match self {
            PacketType::Telemetry => 0b00,
            PacketType::Telecommand => 0b01,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SequenceFlags {
    Continuation = 0b00,
    FirstSegment = 0b01,
    LastSegment = 0b10,
    Unsegmented = 0b11,
}
impl SequenceFlags {
    pub fn from_bits(bits: u8) -> Self {
        match (bits & 0b10 != 0, bits & 0b01 != 0) {
            (false, false) => SequenceFlags::Continuation,
            (false, true) => SequenceFlags::FirstSegment,
            (true, false) => SequenceFlags::LastSegment,
            (true, true) => SequenceFlags::Unsegmented,
        }
    }

    pub fn to_bits(self) -> u8 {
        match self {
            SequenceFlags::Continuation => 0b00,
            SequenceFlags::FirstSegment => 0b01,
            SequenceFlags::LastSegment => 0b10,
            SequenceFlags::Unsegmented => 0b11,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SequenceCount {
    value: u16,
}
impl SequenceCount {
    pub fn new(value: u16) -> Result<Self, PacketError> {
        if value > 0x3FFF {
            return Err(PacketError::InvalidSequenceCount(value));
        }
        Ok(Self { value })
    }

    pub fn next(self) -> Self {
        Self {
            value: (self.value + 1) & 0x3FFF,
        }
    }

    pub fn value(&self) -> u16 {
        self.value
    }
}
impl TryFrom<u16> for SequenceCount {
    type Error = PacketError;

    fn try_from(value: u16) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PrimaryHeader {
    packet_type: PacketType,
    secondary_header_flag: bool,
    apid: Apid,
    sequence_flags: SequenceFlags,
    sequence_count: SequenceCount,
    packet_data_length: u16,
}
impl PrimaryHeader {
    pub fn parse(bytes: &[u8; 6]) -> Result<Self, PacketError> {
        let packet_identification = u16::from_be_bytes([bytes[0], bytes[1]]);
        let packet_sequence_control = u16::from_be_bytes([bytes[2], bytes[3]]);
        let packet_data_length = u16::from_be_bytes([bytes[4], bytes[5]]);

        let version = (packet_identification >> 13) as u8;
        if version != 0 {
            return Err(PacketError::InvalidVersion(version));
        }

        let packet_type = PacketType::from_bit(packet_identification & 0x1000 != 0);
        let secondary_header_flag = packet_identification & 0x0800 != 0;
        let apid = Apid::try_from(packet_identification & 0x07FF)?;

        let sequence_flags =
            SequenceFlags::from_bits(((packet_sequence_control) >> 14 & 0x0003) as u8);
        let sequence_count = SequenceCount::try_from(packet_sequence_control & 0x3FFF)?;

        Ok(Self {
            packet_type,
            secondary_header_flag,
            apid,
            sequence_flags,
            sequence_count,
            packet_data_length,
        })
    }

    pub fn serialize(&self) -> [u8; 6] {
        let packet_identification = ((self.packet_type.to_bits() as u16) << 12)
            | ((self.secondary_header_flag as u16) << 11)
            | self.apid.value();

        let packet_sequence_control =
            ((self.sequence_flags.to_bits() as u16) << 14) | self.sequence_count.value();

        let mut bytes = [0u8; 6];
        bytes[0..2].copy_from_slice(&packet_identification.to_be_bytes());
        bytes[2..4].copy_from_slice(&packet_sequence_control.to_be_bytes());
        bytes[4..6].copy_from_slice(&self.packet_data_length.to_be_bytes());

        bytes
    }

    pub fn packet_data_length(&self) -> u16 {
        self.packet_data_length
    }

    pub fn apid(&self) -> Apid {
        self.apid
    }

    pub fn packet_type(&self) -> PacketType {
        self.packet_type
    }

    pub fn secondary_header_flag(&self) -> bool {
        self.secondary_header_flag
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    proptest! {
        #[test]
        fn stays_in_range(n in 0u16..=16383){
            let seq_count = SequenceCount::new(n).unwrap();
            let next_seq_count = seq_count.next();
            prop_assert_eq!(next_seq_count.value(), (n+1) % 16384);
        }
    }

    #[test]
    fn test_apid_valid() {
        let apid1 = Apid::new(0x0000);
        let apid2 = Apid::new(0x07FF);
        assert!(apid1.is_ok());
        assert!(apid2.is_ok());
    }

    #[test]
    fn test_apid_invalid() {
        let apid1 = Apid::new(0x0800);
        let apid2 = Apid::new(u16::MAX);

        assert!(apid1.is_err());
        assert!(apid2.is_err());
    }

    #[test]
    fn round_trip() {
        let values = [0x0000, 0x0001, 0x07FF];
        for &value in values.iter() {
            let apid = Apid::new(value).unwrap();
            assert_eq!(apid.value(), value);
        }
    }

    #[test]
    fn test_packet_type_from_bit() {
        assert_eq!(PacketType::from_bit(false), PacketType::Telemetry);
        assert_eq!(PacketType::from_bit(true), PacketType::Telecommand);
    }

    #[test]
    fn test_packet_type_to_bits() {
        assert_eq!(PacketType::Telemetry.to_bits(), 0b00);
        assert_eq!(PacketType::Telecommand.to_bits(), 0b01);
    }

    #[test]
    fn test_sequence_flags_from_bits() {
        let values = [
            (0b00, SequenceFlags::Continuation),
            (0b01, SequenceFlags::FirstSegment),
            (0b10, SequenceFlags::LastSegment),
            (0b11, SequenceFlags::Unsegmented),
        ];

        for (bits, expected) in values {
            assert_eq!(SequenceFlags::from_bits(bits), expected);
        }

        assert_eq!(SequenceFlags::from_bits(0b100), SequenceFlags::Continuation);
        assert_eq!(SequenceFlags::from_bits(0b101), SequenceFlags::FirstSegment);
    }

    #[test]
    fn test_sequence_flags_to_bits() {
        let values = [
            (SequenceFlags::Continuation, 0b00),
            (SequenceFlags::FirstSegment, 0b01),
            (SequenceFlags::LastSegment, 0b10),
            (SequenceFlags::Unsegmented, 0b11),
        ];

        for (flags, bits) in values {
            assert_eq!(flags.to_bits(), bits);
        }
    }

    #[test]
    fn test_sequence_flags_round_trip() {
        for bits in 0b00..=0b11 {
            assert_eq!(SequenceFlags::from_bits(bits).to_bits(), bits);
        }
    }

    #[test]
    fn test_wraps() {
        let seq_count = SequenceCount::new(0x3FFF).unwrap();
        let next_seq_count = seq_count.next();
        assert_eq!(next_seq_count.value(), 0);

        let next_seq_count = next_seq_count.next();
        assert_eq!(next_seq_count.value(), 1);
    }

    #[test]
    fn primary_header_serialize_writes_all_fields() {
        let header = PrimaryHeader {
            packet_type: PacketType::Telecommand,
            secondary_header_flag: true,
            apid: Apid::new(0x0123).unwrap(),
            sequence_flags: SequenceFlags::LastSegment,
            sequence_count: SequenceCount::new(0x2345).unwrap(),
            packet_data_length: 0xABCD,
        };

        assert_eq!(header.serialize(), [0x19, 0x23, 0xA3, 0x45, 0xAB, 0xCD]);
    }

    #[test]
    fn primary_header_parse_round_trips_serialized_values() {
        let headers = [
            PrimaryHeader {
                packet_type: PacketType::Telemetry,
                secondary_header_flag: false,
                apid: Apid::new(0).unwrap(),
                sequence_flags: SequenceFlags::Continuation,
                sequence_count: SequenceCount::new(0).unwrap(),
                packet_data_length: 0,
            },
            PrimaryHeader {
                packet_type: PacketType::Telecommand,
                secondary_header_flag: true,
                apid: Apid::new(0x07FF).unwrap(),
                sequence_flags: SequenceFlags::Unsegmented,
                sequence_count: SequenceCount::new(0x3FFF).unwrap(),
                packet_data_length: u16::MAX,
            },
            PrimaryHeader {
                packet_type: PacketType::Telemetry,
                secondary_header_flag: true,
                apid: Apid::new(0x0345).unwrap(),
                sequence_flags: SequenceFlags::FirstSegment,
                sequence_count: SequenceCount::new(0x1234).unwrap(),
                packet_data_length: 0x5678,
            },
        ];

        for header in headers {
            let bytes = header.serialize();
            let parsed = PrimaryHeader::parse(&bytes).unwrap();
            assert_eq!(parsed.serialize(), bytes);
        }
    }

    proptest! {
        #[test]
        fn primary_header_field_round_trip(
            packet_type in any::<bool>(),
            secondary_header_flag in any::<bool>(),
            apid in 0u16..=2047,
            sequence_flags in 0u8..=3,
            sequence_count in 0u16..=16383,
            packet_data_length in any::<u16>(),
        ){
            let header = PrimaryHeader {
                packet_type: PacketType::from_bit(packet_type),
                secondary_header_flag,
                apid: Apid::try_from(apid).unwrap(),
                sequence_flags: SequenceFlags::from_bits(sequence_flags),
                sequence_count: SequenceCount::try_from(sequence_count).unwrap(),
                packet_data_length,
            };

            let bytes = header.serialize();
            let parsed = PrimaryHeader::parse(&bytes).unwrap();

            prop_assert_eq!(parsed, header);
        }
    }

    proptest! {
        #[test]
        fn primary_header_wire_round_trip(mut bytes in any::<[u8; 6]>()){
            bytes[0] &= 0x1F;

            let parsed = PrimaryHeader::parse(&bytes).unwrap();

            prop_assert_eq!(parsed.serialize(), bytes);
        }
    }

    #[test]
    fn primary_header_parse_rejects_nonzero_version() {
        let bytes = [0x20, 0x00, 0, 0, 0, 0];

        assert!(matches!(
            PrimaryHeader::parse(&bytes),
            Err(PacketError::InvalidVersion(1))
        ));
    }
}
