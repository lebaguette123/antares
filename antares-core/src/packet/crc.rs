pub fn crc16(data: &[u8]) -> u16 {
    let mut crc: u16 = 0xFFFF;

    for &byte in data {
        crc ^= (byte as u16) << 8;
        for _ in 0..8 {
            if crc & 0x8000 != 0 {
                crc = (crc << 1) ^ 0x1021;
            } else {
                crc <<= 1;
            }
        }
    }

    crc
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_crc16() {
        let crc = crc16(b"123456789");
        assert_eq!(crc, 0x29B1);
    }

    #[test]
    fn test_crc16_empty() {
        let crc = crc16(b"");
        assert_eq!(crc, 0xFFFF);
    }

    #[test]
    fn flip_bit() {
        let mut data = *b"123456789";
        let before = crc16(&data);

        for i in 0..data.len() {
            for bit in 0..8 {
                data[i] ^= 1 << bit;
                let after = crc16(&data);
                assert_ne!(before, after);
                data[i] ^= 1 << bit;
            }
        }
    }

    #[test]
    fn append_crc() {
        let crc = crc16(b"123456789");
        let mut msg = [0u8; 11];
        msg[..9].copy_from_slice(b"123456789");
        msg[9..].copy_from_slice(&crc.to_be_bytes());
        assert_eq!(crc16(&msg), 0);
    }
}
