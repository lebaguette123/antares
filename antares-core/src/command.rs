mod dispatcher;
mod error;

use crate::command::error::CmdError;
use crate::packet::{crc16, Apid, Packet, PacketType};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FunctionCode(u8);
impl FunctionCode {
    pub fn new(code: u8) -> Self {
        Self(code)
    }

    pub fn value(&self) -> u8 {
        self.0
    }
}

const FUNCTION_CODE_LEN: usize = 1;
const CRC_LEN: usize = 2;
const MIN_DATA_LEN: usize = FUNCTION_CODE_LEN + CRC_LEN;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Command<'a> {
    apid: Apid,
    function_code: FunctionCode,
    args: &'a [u8],
}
impl<'a> Command<'a> {
    pub fn apid(&self) -> Apid {
        self.apid
    }

    pub fn function_code(&self) -> FunctionCode {
        self.function_code
    }

    pub fn args(&self) -> &'a [u8] {
        self.args
    }

    pub fn parse(bytes: &'a [u8]) -> Result<Command<'a>, CmdError> {
        let packet = Packet::parse(bytes)?;
        if packet.header.packet_type() != PacketType::Telecommand {
            return Err(CmdError::WrongPacketType);
        }

        if !packet.header.secondary_header_flag() {
            return Err(CmdError::MissingSecondaryHeader);
        }

        if packet.data.len() < MIN_DATA_LEN {
            return Err(CmdError::DataFieldTooShort {
                needed: MIN_DATA_LEN,
                available: packet.data.len(),
            });
        }

        match crc16(bytes) {
            0 => Ok(Command {
                apid: packet.header.apid(),
                function_code: FunctionCode::new(packet.data[0]),
                args: &packet.data[FUNCTION_CODE_LEN..packet.data.len() - CRC_LEN],
            }),
            crc => Err(CmdError::CrcMismatch { residue: crc }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::packet::PacketError;
    use proptest::prelude::*;
    use std::vec::Vec;

    fn packet_header_bytes(
        apid: u16,
        packet_type: PacketType,
        secondary_header_flag: bool,
        data_len: usize,
    ) -> Vec<u8> {
        assert!(apid <= 0x07FF);
        assert!(data_len > 0);

        let type_bit = match packet_type {
            PacketType::Telemetry => 0,
            PacketType::Telecommand => 1,
        };
        let packet_identification =
            ((type_bit as u16) << 12) | ((secondary_header_flag as u16) << 11) | apid;
        let sequence_flags = 0b11u16;
        let sequence_count = 0x0123u16;
        let packet_sequence_control = (sequence_flags << 14) | sequence_count;
        let packet_data_length = u16::try_from(data_len - 1).unwrap();

        let mut bytes = Vec::with_capacity(6 + data_len);
        bytes.extend_from_slice(&packet_identification.to_be_bytes());
        bytes.extend_from_slice(&packet_sequence_control.to_be_bytes());
        bytes.extend_from_slice(&packet_data_length.to_be_bytes());
        bytes
    }

    fn packet_bytes(
        apid: u16,
        packet_type: PacketType,
        secondary_header_flag: bool,
        data: &[u8],
    ) -> Vec<u8> {
        let mut bytes = packet_header_bytes(apid, packet_type, secondary_header_flag, data.len());
        bytes.extend_from_slice(data);
        bytes
    }

    fn command_bytes_with_header(
        apid: u16,
        function_code: u8,
        args: &[u8],
        packet_type: PacketType,
        secondary_header_flag: bool,
    ) -> Vec<u8> {
        let data_len = FUNCTION_CODE_LEN + args.len() + CRC_LEN;
        let mut bytes = packet_header_bytes(apid, packet_type, secondary_header_flag, data_len);
        bytes.push(function_code);
        bytes.extend_from_slice(args);
        let checksum = crc16(&bytes);
        bytes.extend_from_slice(&checksum.to_be_bytes());
        assert_eq!(crc16(&bytes), 0);
        bytes
    }

    fn command_bytes(apid: u16, function_code: u8, args: &[u8]) -> Vec<u8> {
        command_bytes_with_header(apid, function_code, args, PacketType::Telecommand, true)
    }

    #[test]
    fn parses_command_with_args() {
        let bytes = command_bytes(0x0567, 0xA4, &[0x12, 0x34, 0x56]);

        let command = Command::parse(&bytes).unwrap();

        assert_eq!(command.apid().value(), 0x0567);
        assert_eq!(command.function_code().value(), 0xA4);
        assert_eq!(command.args(), &[0x12, 0x34, 0x56]);
    }

    #[test]
    fn parses_command_without_args() {
        let bytes = command_bytes(0x0012, 0x7F, &[]);
        let packet = Packet::parse(&bytes).unwrap();

        assert_eq!(packet.data.len(), MIN_DATA_LEN);
        let command = Command::parse(&bytes).unwrap();

        assert_eq!(command.apid().value(), 0x0012);
        assert_eq!(command.function_code().value(), 0x7F);
        assert!(command.args().is_empty());
    }

    #[test]
    fn packet_length_errors_pass_through() {
        let mut truncated = command_bytes(0x0001, 0x02, &[0x03, 0x04]);
        truncated.pop();
        let expected = truncated.len() + 1;

        assert!(matches!(
            Command::parse(&truncated),
            Err(CmdError::Packet(PacketError::LengthMismatch { expected: actual_expected, actual }))
                if actual_expected == expected && actual == truncated.len()
        ));

        let mut trailing = command_bytes(0x0001, 0x02, &[0x03, 0x04]);
        trailing.push(0xFF);
        let expected = trailing.len() - 1;

        assert!(matches!(
            Command::parse(&trailing),
            Err(CmdError::Packet(PacketError::LengthMismatch { expected: actual_expected, actual }))
                if actual_expected == expected && actual == trailing.len()
        ));
    }

    #[test]
    fn rejects_wrong_packet_type_with_valid_crc() {
        let bytes = command_bytes_with_header(0x0011, 0x22, &[0x33], PacketType::Telemetry, true);

        assert_eq!(Command::parse(&bytes), Err(CmdError::WrongPacketType));
    }

    #[test]
    fn rejects_missing_secondary_header_with_valid_crc() {
        let bytes =
            command_bytes_with_header(0x0011, 0x22, &[0x33], PacketType::Telecommand, false);

        assert_eq!(
            Command::parse(&bytes),
            Err(CmdError::MissingSecondaryHeader)
        );
    }

    #[test]
    fn rejects_data_fields_shorter_than_function_code_and_crc() {
        for data in [&[0xAA][..], &[0xAA, 0xBB][..]] {
            let bytes = packet_bytes(0x0011, PacketType::Telecommand, true, data);

            assert!(matches!(
                Command::parse(&bytes),
                Err(CmdError::DataFieldTooShort { needed, available })
                    if needed == MIN_DATA_LEN && available == data.len()
            ));
        }
    }

    #[test]
    fn rejects_crc_corruption_in_header_data_and_checksum() {
        let valid = command_bytes(0x0011, 0x22, &[0x33, 0x44]);
        let corrupted_indices = [1, 6, 7, valid.len() - 2, valid.len() - 1];

        for index in corrupted_indices {
            let mut corrupted = valid.clone();
            corrupted[index] ^= 0x01;

            assert!(
                matches!(
                    Command::parse(&corrupted),
                    Err(CmdError::CrcMismatch { .. })
                ),
                "single-bit corruption at byte {index} was not rejected by CRC"
            );
        }
    }

    #[test]
    fn wrong_packet_type_takes_priority_over_crc_failure() {
        let mut bytes =
            command_bytes_with_header(0x0011, 0x22, &[0x33], PacketType::Telemetry, true);
        let last = bytes.len() - 1;
        bytes[last] ^= 0x01;

        assert_eq!(Command::parse(&bytes), Err(CmdError::WrongPacketType));
    }

    proptest! {
        #[test]
        fn command_round_trip(apid in 0u16..=0x07FF, function_code in any::<u8>(), args in prop::collection::vec(any::<u8>(), 0..=64)) {
            let bytes = command_bytes(apid, function_code, &args);

            let command = Command::parse(&bytes).unwrap();
            prop_assert_eq!(command.apid().value(), apid);
            prop_assert_eq!(command.function_code().value(), function_code);
            prop_assert_eq!(command.args(), args.as_slice());
        }

        #[test]
        fn any_single_bit_flip_is_rejected(apid in 0u16..=0x07FF, function_code in any::<u8>(), args in prop::collection::vec(any::<u8>(), 0..=64), bit_index in any::<usize>()) {
            let mut bytes = command_bytes(apid, function_code, &args);
            let bit_index = bit_index % (bytes.len() * 8);
            bytes[bit_index / 8] ^= 1 << (bit_index % 8);

            prop_assert!(Command::parse(&bytes).is_err());
        }
    }
}
