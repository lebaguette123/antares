use crate::packet::error::PacketError;
use crate::packet::header::PrimaryHeader;

pub struct Packet<'a> {
    pub header: PrimaryHeader,
    pub data: &'a [u8],
}
impl<'a> Packet<'a> {
    pub fn parse(bytes: &'a [u8]) -> Result<Self, PacketError> {
        let length = bytes.len();
        if length < 7 {
            return Err(PacketError::BufferTooShort {
                needed: 7,
                available: length,
            });
        }
        let header = PrimaryHeader::parse(<&[u8; 6]>::try_from(&bytes[0..6]).unwrap())?;

        let total = 7 + header.packet_data_length() as usize;
        if length != total {
            return Err(PacketError::LengthMismatch {
                expected: total,
                actual: length,
            });
        }
        let data = &bytes[6..total];

        Ok(Self { header, data })
    }

    pub fn serialize<'b>(&self, out: &'b mut [u8]) -> Result<&'b [u8], PacketError> {
        let data_len = self.header.packet_data_length() as usize + 1;
        let total = 6 + data_len;
        if out.len() < total {
            return Err(PacketError::BufferTooShort {
                needed: total,
                available: out.len(),
            });
        }
        if data_len != self.data.len() {
            return Err(PacketError::LengthMismatch {
                expected: total,
                actual: 6 + self.data.len(),
            });
        }

        out[0..6].copy_from_slice(&self.header.serialize());
        out[6..total].copy_from_slice(self.data);

        Ok(&out[0..total])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn parse_returns_header_and_data() {
        let bytes = [0x01, 0x23, 0x40, 0x05, 0x00, 0x03, 0xAA, 0xBB, 0xCC, 0xDD];

        let packet = Packet::parse(&bytes).unwrap();

        assert_eq!(
            packet.header.serialize(),
            [0x01, 0x23, 0x40, 0x05, 0x00, 0x03]
        );
        assert_eq!(packet.data, &[0xAA, 0xBB, 0xCC, 0xDD]);
    }

    #[test]
    fn parse_accepts_packet_with_single_data_byte() {
        let bytes = [0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xAA];

        let packet = Packet::parse(&bytes).unwrap();

        assert_eq!(packet.data, &[0xAA]);
    }

    #[test]
    fn parse_rejects_buffers_shorter_than_header_and_length_field() {
        for length in 0..7 {
            let bytes = [0u8; 6];

            assert!(matches!(
                Packet::parse(&bytes[..length]),
                Err(PacketError::BufferTooShort { needed, available }) if needed == 7 && available == length
            ));
        }
    }

    #[test]
    fn parse_propagates_header_errors() {
        let bytes = [0x20, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00];

        assert!(matches!(
            Packet::parse(&bytes),
            Err(PacketError::InvalidVersion(1))
        ));
    }

    #[test]
    fn parse_rejects_packet_with_wrong_length() {
        let expected = 9;
        let short_bytes = [0x00, 0x00, 0x00, 0x00, 0x00, 0x02, 0xAA, 0xBB];

        assert!(matches!(
            Packet::parse(&short_bytes),
            Err(PacketError::LengthMismatch { expected: actual_expected, actual })
                if actual_expected == expected && actual == short_bytes.len()
        ));

        let long_bytes = [0x00, 0x00, 0x00, 0x00, 0x00, 0x02, 0xAA, 0xBB, 0xCC, 0xDD];

        assert!(matches!(
            Packet::parse(&long_bytes),
            Err(PacketError::LengthMismatch { expected: actual_expected, actual })
                if actual_expected == expected && actual == long_bytes.len()
        ));
    }

    proptest! {
        #[test]
        fn packet_round_trip(
            data in prop::collection::vec(any::<u8>(), 1..=65536),
            mut header_bytes in any::<[u8; 6]>(),
        ) {
            header_bytes[0] &= 0x1F;
            header_bytes[4..6].copy_from_slice(&((data.len() - 1) as u16).to_be_bytes());

            let header = PrimaryHeader::parse(&header_bytes).unwrap();
            let packet = Packet {
                header,
                data: &data,
            };
            let mut buffer = [0u8; 65542];

            let serialized = packet.serialize(&mut buffer).unwrap();
            let parsed = Packet::parse(serialized).unwrap();

            prop_assert_eq!(parsed.header, packet.header);
            prop_assert_eq!(parsed.data, packet.data);
        }
    }
}
