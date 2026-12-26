//! Solarman V5, the local protocol of the loggers (TCP port 8899): a Modbus RTU frame wrapped as
//! `A5 · length (2, LE) · control (2) · sequence (2) · logger serial (4, LE) · payload · checksum · 15`.

use breezone_module_sdk::{Error, Result};

const UNIT: u8 = 1;
/// Header and end of a frame, without its payload.
const AROUND: usize = 13;

/// CRC-16/MODBUS.
pub fn crc16(data: &[u8]) -> u16 {
    let mut crc = 0xffffu16;
    for b in data {
        crc ^= u16::from(*b);
        for _ in 0..8 {
            crc = if crc & 1 != 0 { (crc >> 1) ^ 0xa001 } else { crc >> 1 };
        }
    }
    crc
}

pub fn checksum(frame: &[u8]) -> u8 {
    frame.iter().fold(0u8, |sum, b| sum.wrapping_add(*b))
}

/// A frame around `payload`.
pub fn wrap(control: u8, sequence: u16, logger: u32, payload: &[u8]) -> Vec<u8> {
    let mut out = vec![0xa5];
    out.extend((payload.len() as u16).to_le_bytes());
    out.extend([0x10, control]);
    out.extend(sequence.to_le_bytes());
    out.extend(logger.to_le_bytes());
    out.extend(payload);
    out.push(checksum(&out[1..]));
    out.push(0x15);
    out
}

/// The request that carries `pdu` (a Modbus function and its data).
pub fn request(logger: u32, sequence: u8, pdu: &[u8]) -> Vec<u8> {
    // Frame type 2 (inverter), sensor type 0, then three times (total, power on, offset) at 0.
    let mut payload = vec![2];
    payload.extend([0; 14]);
    let rtu = [&[UNIT], pdu].concat();
    payload.extend(&rtu);
    payload.extend(crc16(&rtu).to_le_bytes());
    wrap(0x45, sequence.into(), logger, &payload)
}

/// What the logger answered.
#[derive(Debug, Clone, PartialEq)]
pub enum Said {
    /// The function and the data of the inverter's answer.
    Pdu(Vec<u8>),
    /// The logger is there, the inverter did not answer it.
    Nothing,
}

/// The answer to the request `sequence` in what came. The heartbeats of the logger, and answers
/// that come late, are skipped.
pub fn take(buffer: &mut Vec<u8>, logger: u32, sequence: u8) -> Result<Option<Said>> {
    loop {
        // Some loggers put a few bytes of their own between two frames.
        let start = buffer.iter().position(|b| *b == 0xa5).unwrap_or(buffer.len());
        buffer.drain(..start);
        if buffer.len() < 3 {
            return Ok(None);
        }
        let len = usize::from(u16::from_le_bytes([buffer[1], buffer[2]])) + AROUND;
        if buffer.len() < len {
            return Ok(None);
        }
        let frame: Vec<u8> = buffer.drain(..len).collect();
        if frame[len - 1] != 0x15 || checksum(&frame[1..len - 2]) != frame[len - 2] {
            return Err(Error::Invalid("corrupted answer of the logger".into()));
        }
        if frame[4] != 0x15 || frame[5] != sequence {
            continue;
        }
        if frame[7..11] != logger.to_le_bytes() {
            return Err(Error::Invalid("answer of another logger: check its serial number".into()));
        }
        // Frame type, status, then three times: 14 bytes before the Modbus frame.
        return inverter_answer(frame.get(25..len - 2).unwrap_or_default()).map(Some);
    }
}

fn inverter_answer(rtu: &[u8]) -> Result<Said> {
    if rtu.len() < 5 {
        return Ok(Said::Nothing);
    }
    // By what the frame says of itself: some loggers add two bytes after the CRC.
    let len = if rtu[1] & 0x80 != 0 { 5 } else { usize::from(rtu[2]) + 5 };
    let frame = rtu.get(..len).ok_or_else(|| Error::Invalid("incomplete answer of the inverter".into()))?;
    if crc16(&frame[..len - 2]).to_le_bytes() != frame[len - 2..] {
        return Err(Error::Invalid("corrupted answer of the inverter (CRC)".into()));
    }
    Ok(Said::Pdu(frame[1..len - 2].to_vec()))
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOGGER: u32 = 2_712_345_678;

    fn answer(sequence: u8, rtu: &[u8]) -> Vec<u8> {
        let payload = [&[2, 1][..], &[0; 12], rtu].concat();
        // The logger counts its own frames in the second byte.
        wrap(0x15, u16::from_le_bytes([sequence, 0x33]), LOGGER, &payload)
    }

    fn rtu(pdu: &[u8]) -> Vec<u8> {
        let frame = [&[UNIT], pdu].concat();
        [&frame[..], &crc16(&frame).to_le_bytes()].concat()
    }

    #[test]
    fn a_request() {
        assert_eq!(crc16(b"123456789"), 0x4b37);
        let f = request(LOGGER, 7, &[3, 0, 0, 0, 1]);
        assert_eq!((f[0], &f[3..7], &f[7..11]), (0xa5, &[0x10, 0x45, 7, 0][..], &LOGGER.to_le_bytes()[..]));
        assert_eq!((f.len(), f[11], &f[26..34]), (13 + 15 + 8, 2, &[1, 3, 0, 0, 0, 1, 0x84, 0x0a][..]));
    }

    #[test]
    fn the_answer_among_others() {
        let heartbeat = wrap(0x47, 1, LOGGER, &[0; 5]);
        let late = answer(6, &rtu(&[3, 2, 0, 9]));
        let mut buffer = [heartbeat, late, answer(7, &rtu(&[3, 2, 0, 5]))].concat();
        let rest = buffer.split_off(buffer.len() - 4);
        assert_eq!(take(&mut buffer, LOGGER, 7).unwrap(), None, "a piece is missing");
        buffer.extend(rest);
        assert_eq!(take(&mut buffer, LOGGER, 7).unwrap(), Some(Said::Pdu(vec![3, 2, 0, 5])));
    }

    #[test]
    fn odd_answers() {
        let doubled = [rtu(&[3, 2, 0, 5]), vec![0, 0]].concat();
        assert_eq!(take(&mut answer(1, &doubled), LOGGER, 1).unwrap(), Some(Said::Pdu(vec![3, 2, 0, 5])));
        assert_eq!(take(&mut answer(1, &rtu(&[0x83, 2])), LOGGER, 1).unwrap(), Some(Said::Pdu(vec![0x83, 2])));
        assert_eq!(take(&mut answer(1, &[]), LOGGER, 1).unwrap(), Some(Said::Nothing));
        assert!(take(&mut answer(1, &rtu(&[3, 2, 0, 5])), LOGGER + 1, 1).is_err());
        let mut bad = answer(1, &rtu(&[3, 2, 0, 5]));
        bad[28] ^= 1;
        assert!(take(&mut bad, LOGGER, 1).is_err());
    }
}
