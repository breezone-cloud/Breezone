//! The few packets of MQTT 3.1 a machine and its client exchange.

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Packet {
    /// 0 is accepted, 4 and 5 are refusals of the key.
    Welcome(u8),
    Message(Vec<u8>),
    /// A message sent was received.
    Received,
    Other,
}

/// Takes the first whole packet out of `buffer`.
pub fn cut(buffer: &mut Vec<u8>) -> Option<Packet> {
    let (mut length, mut at) = (0usize, 1);
    loop {
        let b = *buffer.get(at)?;
        length |= usize::from(b & 0x7f) << (7 * (at - 1));
        at += 1;
        if b & 0x80 == 0 || at > 4 {
            break;
        }
    }
    if buffer.len() < at + length {
        return None;
    }
    let whole: Vec<u8> = buffer.drain(..at + length).collect();
    let body = &whole[at..];
    Some(match whole[0] >> 4 {
        2 => Packet::Welcome(body.get(1).copied().unwrap_or(u8::MAX)),
        3 => {
            let topic = body.first().zip(body.get(1)).map_or(0, |(a, b)| usize::from(u16::from_be_bytes([*a, *b])));
            let id = if whole[0] & 6 == 0 { 0 } else { 2 };
            Packet::Message(body.get(2 + topic + id..).unwrap_or_default().to_vec())
        }
        4 => Packet::Received,
        _ => Packet::Other,
    })
}

fn packet(first: u8, body: &[u8]) -> Vec<u8> {
    let mut out = vec![first];
    let mut n = body.len();
    loop {
        let more = n > 0x7f;
        out.push((n & 0x7f) as u8 | if more { 0x80 } else { 0 });
        n >>= 7;
        if !more {
            break;
        }
    }
    out.extend(body);
    out
}

fn text(out: &mut Vec<u8>, t: &str) {
    out.extend((t.len() as u16).to_be_bytes());
    out.extend(t.as_bytes());
}

pub fn hello(client: &str, user: &str, password: &str, alive_s: u16) -> Vec<u8> {
    let mut b = vec![];
    text(&mut b, "MQIsdp");
    b.push(3);
    // A user, a password, a session of its own.
    b.push(0xc2);
    b.extend(alive_s.to_be_bytes());
    for t in [client, user, password] {
        text(&mut b, t);
    }
    packet(0x10, &b)
}

pub fn listen(topic: &str) -> Vec<u8> {
    let mut b = vec![0, 1];
    text(&mut b, topic);
    b.push(0);
    packet(0x82, &b)
}

/// `id`: the machine says it received the message.
pub fn say(topic: &str, id: Option<u16>, message: &str) -> Vec<u8> {
    let mut b = vec![];
    text(&mut b, topic);
    if let Some(id) = id {
        b.extend(id.to_be_bytes());
    }
    b.extend(message.as_bytes());
    packet(if id.is_some() { 0x32 } else { 0x30 }, &b)
}
