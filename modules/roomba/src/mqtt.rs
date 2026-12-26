//! The little of MQTT 3.1.1 a robot speaks: one session on a stream, messages both ways.

pub const PING: [u8; 2] = [0xc0, 0];
pub const DISCONNECT: [u8; 2] = [0xe0, 0];
/// The largest packet read (the state of a robot with its maps is a few tens of kilobytes).
const MAX_PACKET: usize = 1 << 20;

#[derive(Debug, PartialEq)]
pub enum Packet {
    /// The answer to the connection: 0 when accepted.
    Connected(u8),
    Message {
        topic: String,
        payload: Vec<u8>,
        /// To acknowledge (QoS 1).
        id: Option<u16>,
    },
    Other,
}

fn packet(first: u8, body: &[u8]) -> Vec<u8> {
    let mut out = vec![first];
    let mut n = body.len();
    loop {
        let b = (n % 128) as u8;
        n /= 128;
        out.push(if n > 0 { b | 0x80 } else { b });
        if n == 0 {
            break;
        }
    }
    out.extend(body);
    out
}

fn text(out: &mut Vec<u8>, s: &str) {
    out.extend((s.len() as u16).to_be_bytes());
    out.extend(s.as_bytes());
}

pub fn connect(id: &str, password: &str, keep_alive_s: u16) -> Vec<u8> {
    let mut b = vec![];
    text(&mut b, "MQTT");
    b.extend([4, 0xc0]);
    b.extend(keep_alive_s.to_be_bytes());
    text(&mut b, id);
    text(&mut b, id);
    text(&mut b, password);
    packet(0x10, &b)
}

pub fn subscribe(topic: &str) -> Vec<u8> {
    let mut b = vec![0, 1];
    text(&mut b, topic);
    b.push(0);
    packet(0x82, &b)
}

pub fn publish(topic: &str, payload: &[u8]) -> Vec<u8> {
    let mut b = vec![];
    text(&mut b, topic);
    b.extend(payload);
    packet(0x30, &b)
}

pub fn acknowledge(id: u16) -> Vec<u8> {
    packet(0x40, &id.to_be_bytes())
}

/// The next whole packet of the stream, taken from it; an error when it is not MQTT.
pub fn next(buf: &mut Vec<u8>) -> Result<Option<Packet>, &'static str> {
    let (mut len, mut at) = (0usize, 1);
    loop {
        let Some(b) = buf.get(at) else { return Ok(None) };
        len |= usize::from(b & 0x7f) << (7 * (at - 1));
        at += 1;
        if b & 0x80 == 0 {
            break;
        }
        if at > 4 {
            return Err("not MQTT");
        }
    }
    if len > MAX_PACKET {
        return Err("packet too large");
    }
    if buf.len() < at + len {
        return Ok(None);
    }
    let rest = buf.split_off(at + len);
    let whole = std::mem::replace(buf, rest);
    let (first, body) = (whole[0], &whole[at..]);
    Ok(Some(match first >> 4 {
        2 => Packet::Connected(*body.get(1).ok_or("empty answer")?),
        3 => {
            let n = usize::from(u16::from_be_bytes([*body.first().ok_or("empty message")?, *body.get(1).ok_or("empty message")?]));
            let topic = String::from_utf8_lossy(body.get(2..2 + n).ok_or("message cut")?).into_owned();
            let mut payload = &body[2 + n..];
            let mut id = None;
            if first & 0x06 != 0 {
                id = Some(u16::from_be_bytes([*payload.first().ok_or("message cut")?, *payload.get(1).ok_or("message cut")?]));
                payload = &payload[2..];
            }
            Packet::Message { topic, payload: payload.to_vec(), id }
        }
        _ => Packet::Other,
    }))
}
