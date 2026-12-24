//! The services announced on the local network by mDNS (DNS-SD): a Hue bridge (`_hue._tcp`), a
//! HomeKit accessory (`_hap._tcp`), a Shelly (`_shelly._tcp`)…
//!
//! The question is asked from a port of our own, not 5353 (a "legacy unicast" query, RFC 6762,
//! 6.7): responders answer it directly to that port. It works next to the system's own responder
//! (mDNSResponder, Avahi on a NAS), which holds port 5353 and would get the answers otherwise.
//! Some services never answer such a query (the remote service of Android TV): the same question
//! also leaves from port 5353, shared with the system, and its answers are heard on the group.

use std::collections::HashMap;
use std::net::{Ipv4Addr, Ipv6Addr, SocketAddr};
use std::time::Duration;
use tokio::net::UdpSocket;
use tokio::time::Instant;

const PTR: u16 = 12;
const TXT: u16 = 16;
const SRV: u16 = 33;
const A: u16 = 1;
const AAAA: u16 = 28;

/// An instance of a service, as it announces itself.
#[derive(Debug, Clone, PartialEq)]
pub struct Service {
    /// `_hap._tcp` (without `.local`).
    pub service: String,
    /// Its name ("Module Control").
    pub name: String,
    pub ip: Ipv4Addr,
    pub port: u16,
    /// Its TXT records, keys lowercase.
    pub txt: HashMap<String, String>,
}

/// `_hap._tcp` → `_hap._tcp.local`, lowercase.
fn full(service: &str) -> String {
    let s = service.trim_end_matches('.').to_ascii_lowercase();
    if s.ends_with(".local") {
        s
    } else {
        format!("{s}.local")
    }
}

pub fn query(names: &[(&str, u16)]) -> Vec<u8> {
    let mut out = vec![0, 0, 0, 0, 0, names.len() as u8, 0, 0, 0, 0, 0, 0];
    for (name, kind) in names {
        for label in name.split('.') {
            out.push(label.len() as u8);
            out.extend_from_slice(label.as_bytes());
        }
        out.push(0);
        out.extend_from_slice(&kind.to_be_bytes());
        out.extend_from_slice(&1u16.to_be_bytes());
    }
    out
}

/// A name at `i` (labels, or a pointer to them), and where the bytes after it start.
fn name(msg: &[u8], mut i: usize) -> Option<(String, usize)> {
    let mut labels = vec![];
    let mut end = None;
    for _ in 0..64 {
        let len = *msg.get(i)? as usize;
        if len == 0 {
            return Some((labels.join("."), end.unwrap_or(i + 1)));
        }
        if len & 0xc0 == 0xc0 {
            let pointer = ((len & 0x3f) << 8) | *msg.get(i + 1)? as usize;
            end.get_or_insert(i + 2);
            i = pointer;
            continue;
        }
        labels.push(String::from_utf8_lossy(msg.get(i + 1..i + 1 + len)?).into_owned());
        i += 1 + len;
    }
    None
}

#[derive(Default)]
struct Records {
    /// The services asked (`_hap._tcp.local`), lowercase.
    services: Vec<String>,
    /// Instances of the services, with their service.
    instances: Vec<(String, String)>,
    /// Instance → (host name, port).
    srv: HashMap<String, (String, u16)>,
    /// Instance → TXT keys.
    txt: HashMap<String, HashMap<String, String>>,
    /// Instance → TXT keys, their values as sent (some are binary: a Thread border router's `omr`).
    txt_bytes: HashMap<String, HashMap<String, Vec<u8>>>,
    /// Host name → address.
    a: HashMap<String, Ipv4Addr>,
    /// Host name → its IPv6 addresses.
    aaaa: HashMap<String, Vec<Ipv6Addr>>,
    /// Instance → the address that answered for it (when its own address is not given).
    via: HashMap<String, Ipv4Addr>,
    /// Who answered: the follow-up questions go to them too.
    responders: Vec<Ipv4Addr>,
}

impl Records {
    /// What `other` has more: the instances of the services asked, with their address and
    /// description (the rest of the network talks on the group too).
    fn add(&mut self, other: Records) {
        for (instance, service) in other.instances {
            let key = instance.to_ascii_lowercase();
            if self.instances.iter().any(|(i, _)| i.to_ascii_lowercase() == key) {
                continue;
            }
            if let Some((host, port)) = other.srv.get(&key) {
                if let Some(ip) = other.a.get(host) {
                    self.a.entry(host.clone()).or_insert(*ip);
                }
                if let Some(ips) = other.aaaa.get(host) {
                    self.aaaa.entry(host.clone()).or_insert_with(|| ips.clone());
                }
                self.srv.insert(key.clone(), (host.clone(), *port));
            }
            if let Some(ip) = other.via.get(&key) {
                self.via.insert(key.clone(), *ip);
                if !self.responders.contains(ip) {
                    self.responders.push(*ip);
                }
            }
            if let Some(txt) = other.txt.get(&key) {
                self.txt.insert(key.clone(), txt.clone());
            }
            if let Some(bytes) = other.txt_bytes.get(&key) {
                self.txt_bytes.insert(key, bytes.clone());
            }
            self.instances.push((instance, service));
        }
    }
}

fn read(msg: &[u8], records: &mut Records, from: Option<Ipv4Addr>) -> Option<()> {
    if let Some(ip) = from.filter(|ip| !records.responders.contains(ip)) {
        records.responders.push(ip);
    }
    let count = |at: usize| u16::from_be_bytes([msg[at], msg[at + 1]]) as usize;
    if msg.len() < 12 {
        return None;
    }
    let (questions, answers) = (count(4), count(6) + count(8) + count(10));
    let mut i = 12;
    for _ in 0..questions {
        i = name(msg, i)?.1 + 4;
    }
    for _ in 0..answers {
        let (owner, at) = name(msg, i)?;
        let kind = u16::from_be_bytes([*msg.get(at)?, *msg.get(at + 1)?]);
        let len = u16::from_be_bytes([*msg.get(at + 8)?, *msg.get(at + 9)?]) as usize;
        let data = at + 10;
        let rdata = msg.get(data..data + len)?;
        let owner_l = owner.to_ascii_lowercase();
        match kind {
            PTR if records.services.contains(&owner_l) => {
                let instance = name(msg, data)?.0;
                if !records.instances.iter().any(|(i, _)| *i == instance) {
                    records.instances.push((instance, owner_l));
                }
            }
            SRV if rdata.len() >= 7 => {
                let port = u16::from_be_bytes([rdata[4], rdata[5]]);
                if let Some(ip) = from {
                    records.via.insert(owner_l.clone(), ip);
                }
                records.srv.insert(owner_l, (name(msg, data + 6)?.0.to_ascii_lowercase(), port));
            }
            TXT => {
                let mut keys = HashMap::new();
                let mut bytes = HashMap::new();
                let mut j = 0;
                while j < rdata.len() {
                    let l = rdata[j] as usize;
                    let raw = rdata.get(j + 1..j + 1 + l)?;
                    if let Some(at) = raw.iter().position(|b| *b == b'=') {
                        let key = String::from_utf8_lossy(&raw[..at]).to_ascii_lowercase();
                        keys.insert(key.clone(), String::from_utf8_lossy(&raw[at + 1..]).into_owned());
                        bytes.insert(key, raw[at + 1..].to_vec());
                    }
                    j += 1 + l;
                }
                records.txt.insert(owner_l.clone(), keys);
                records.txt_bytes.insert(owner_l, bytes);
            }
            A if rdata.len() == 4 => {
                records.a.insert(owner_l, Ipv4Addr::new(rdata[0], rdata[1], rdata[2], rdata[3]));
            }
            AAAA if rdata.len() == 16 => {
                let mut bytes = [0u8; 16];
                bytes.copy_from_slice(rdata);
                let list = records.aaaa.entry(owner_l).or_default();
                if !list.contains(&Ipv6Addr::from(bytes)) {
                    list.push(Ipv6Addr::from(bytes));
                }
            }
            _ => {}
        }
        i = data + len;
    }
    Some(())
}

/// The group of mDNS (224.0.0.251:5353), shared with the system's responder.
pub fn group() -> std::io::Result<UdpSocket> {
    use socket2::{Domain, Protocol, Socket, Type};
    let socket = Socket::new(Domain::IPV4, Type::DGRAM, Some(Protocol::UDP))?;
    socket.set_reuse_address(true)?;
    #[cfg(unix)]
    socket.set_reuse_port(true)?;
    socket.bind(&SocketAddr::from((Ipv4Addr::UNSPECIFIED, 5353)).into())?;
    socket.join_multicast_v4(&Ipv4Addr::new(224, 0, 0, 251), &Ipv4Addr::UNSPECIFIED)?;
    socket.set_nonblocking(true)?;
    UdpSocket::from_std(socket.into())
}

async fn listen(socket: &UdpSocket, within: Duration, records: &mut Records) {
    let deadline = tokio::time::Instant::now() + within;
    let mut buf = [0u8; 9000];
    while let Ok(Ok((n, from))) = tokio::time::timeout_at(deadline, socket.recv_from(&mut buf)).await {
        let ip = match from.ip() {
            std::net::IpAddr::V4(ip) => Some(ip),
            std::net::IpAddr::V6(_) => None,
        };
        let _ = read(&buf[..n], records, ip);
    }
}

/// Reads what is answered on the group, until dropped.
async fn overhear(shared: &UdpSocket, said: &mut Records) {
    let mut buf = [0u8; 9000];
    loop {
        match shared.recv_from(&mut buf).await {
            // The highest bit of the flags: an answer.
            Ok((n, SocketAddr::V4(from))) if n > 2 && buf[2] & 0x80 != 0 => {
                let _ = read(&buf[..n], said, Some(*from.ip()));
            }
            Ok(_) => {}
            Err(_) => return std::future::pending().await,
        }
    }
}

/// A follow-up question, to the group and to everyone who answered.
async fn ask(socket: &UdpSocket, group: SocketAddr, records: &Records, questions: &[(&str, u16)], until: Instant) {
    let q = query(questions);
    let to = std::iter::once(group).chain(records.responders.iter().map(|ip| SocketAddr::from((*ip, 5353)))).collect::<Vec<_>>();
    send_all(socket, &q, &to, until).await;
}

/// Sends `data` to each address in turn until `until`. A send can wait forever for the socket to
/// be writable (macOS, with many addresses nobody answers ARP for): it never outlasts the answers.
pub(crate) async fn send_all(socket: &UdpSocket, data: &[u8], to: &[SocketAddr], until: Instant) {
    for addr in to {
        if tokio::time::timeout_at(until, socket.send_to(data, *addr)).await.is_err() {
            return;
        }
    }
}

/// Asks the network for the instances of `services` (`_hap._tcp`), and waits `within` for the
/// answers: the mDNS group, and each address of `hosts` directly (it finds them where multicast
/// does not go, as from a Docker bridge network).
pub async fn browse(services: &[&str], within: Duration, hosts: &[Ipv4Addr]) -> Vec<Service> {
    gather(services, within, hosts, false).await.map(|r| found(&r)).unwrap_or_default()
}

/// An instance with what [`Service`] leaves out.
#[derive(Debug, Clone, PartialEq)]
pub struct Detailed {
    pub service: Service,
    /// The host its SRV record names (`slzb-mr1u.local`), lowercase.
    pub host: Option<String>,
    /// The IPv6 addresses of its host, when it gives them.
    pub ipv6: Vec<Ipv6Addr>,
    /// Its TXT values as sent, keys lowercase.
    pub txt_bytes: HashMap<String, Vec<u8>>,
}

/// As [`browse`], with the IPv6 addresses of each instance's host (asked when not given) and its
/// TXT values as sent: a Thread border router is known by the prefix of its network (`omr`).
pub async fn browse_detailed(services: &[&str], within: Duration, hosts: &[Ipv4Addr]) -> Vec<Detailed> {
    let Some(records) = gather(services, within, hosts, true).await else { return vec![] };
    found(&records)
        .into_iter()
        .map(|service| {
            let key = format!("{}.{}.local", service.name, service.service).to_ascii_lowercase();
            let host = records.srv.get(&key).map(|(host, _)| host.clone());
            let ipv6 = host.as_ref().and_then(|h| records.aaaa.get(h)).cloned().unwrap_or_default();
            let txt_bytes = records.txt_bytes.get(&key).cloned().unwrap_or_default();
            Detailed { service, host, ipv6, txt_bytes }
        })
        .collect()
}

async fn gather(services: &[&str], within: Duration, hosts: &[Ipv4Addr], ipv6: bool) -> Option<Records> {
    if services.is_empty() {
        return None;
    }
    let socket = UdpSocket::bind("0.0.0.0:0").await.ok()?;
    let group = SocketAddr::from((Ipv4Addr::new(224, 0, 0, 251), 5353));
    let mut records = Records { services: services.iter().map(|s| full(s)).collect(), ..Default::default() };
    let names = records.services.clone();
    let question = query(&names.iter().map(|s| (s.as_str(), PTR)).collect::<Vec<_>>());
    let to = std::iter::once(group).chain(hosts.iter().map(|h| SocketAddr::from((*h, 5353)))).collect::<Vec<_>>();
    let shared = self::group().ok();
    if let Some(shared) = &shared {
        send_all(shared, &question, &[group], Instant::now() + within).await;
    }
    // What the group says is read aside: the question of another machine is not an answer.
    let mut said = Records { services: names.clone(), ..Default::default() };
    tokio::select! {
        _ = async {
            send_all(&socket, &question, &to, Instant::now() + within).await;
            listen(&socket, within, &mut records).await;
        } => {}
        _ = async {
            match &shared {
                Some(shared) => overhear(shared, &mut said).await,
                None => std::future::pending().await,
            }
        } => {}
    }
    records.add(said);
    // Some answer the service only: ask them their address and description.
    let missing: Vec<String> = records
        .instances
        .iter()
        .map(|(i, _)| i)
        .filter(|i| !records.srv.contains_key(&i.to_ascii_lowercase()) || !records.txt.contains_key(&i.to_ascii_lowercase()))
        .cloned()
        .collect();
    if !missing.is_empty() {
        let questions: Vec<(&str, u16)> = missing.iter().flat_map(|i| [(i.as_str(), SRV), (i.as_str(), TXT)]).collect();
        ask(&socket, group, &records, &questions, Instant::now() + within / 2).await;
        listen(&socket, within / 2, &mut records).await;
    }
    let hosts: Vec<String> = records.srv.iter().filter(|(i, (h, _))| !records.a.contains_key(h) && !records.via.contains_key(*i)).map(|(_, (h, _))| h.clone()).collect();
    let without_ipv6: Vec<String> = if ipv6 { records.srv.values().map(|(h, _)| h.clone()).filter(|h| !records.aaaa.contains_key(h)).collect() } else { vec![] };
    if !hosts.is_empty() || !without_ipv6.is_empty() {
        let questions: Vec<(&str, u16)> = hosts.iter().map(|h| (h.as_str(), A)).chain(without_ipv6.iter().map(|h| (h.as_str(), AAAA))).collect();
        ask(&socket, group, &records, &questions, Instant::now() + within / 2).await;
        listen(&socket, within / 2, &mut records).await;
    }
    Some(records)
}

/// The instances whose address is known, from the records gathered.
fn found(records: &Records) -> Vec<Service> {
    records
        .instances
        .iter()
        .filter_map(|(instance, service)| {
            let key = instance.to_ascii_lowercase();
            let (host, port) = records.srv.get(&key)?;
            let ip = records.a.get(host).or_else(|| records.via.get(&key))?;
            Some(Service {
                service: service.trim_end_matches(".local").to_string(),
                name: if key.ends_with(&format!(".{service}")) { instance[..instance.len() - service.len() - 1].to_string() } else { instance.clone() },
                ip: *ip,
                port: *port,
                txt: records.txt.get(&key).cloned().unwrap_or_default(),
            })
        })
        .collect()
}

/// The instances of `service` in one message heard on the mDNS group (an announce a device sends
/// when it starts or when its TXT changes, or an answer to anyone's question), sent by `from`.
/// An announce may carry its TXT alone, without the service or the address: the instance is then
/// known by its name, and its address is the sender's (port 0 when not given).
pub fn heard(msg: &[u8], from: Ipv4Addr, service: &str) -> Vec<Service> {
    let wanted = full(service);
    let mut records = Records { services: vec![wanted.clone()], ..Default::default() };
    if read(msg, &mut records, Some(from)).is_none() {
        return vec![];
    }
    let suffix = format!(".{wanted}");
    let mut instances: Vec<String> = records.instances.iter().map(|(i, _)| i.to_ascii_lowercase()).collect();
    for owner in records.srv.keys().chain(records.txt.keys()) {
        if owner.ends_with(&suffix) && !instances.contains(owner) {
            instances.push(owner.clone());
        }
    }
    instances
        .into_iter()
        .filter_map(|key| {
            let txt = records.txt.get(&key).cloned();
            let srv = records.srv.get(&key);
            if txt.is_none() && srv.is_none() {
                return None;
            }
            let name = records.instances.iter().map(|(i, _)| i).find(|i| i.to_ascii_lowercase() == key).cloned().unwrap_or_else(|| key.clone());
            Some(Service {
                service: wanted.trim_end_matches(".local").to_string(),
                name: name.get(..name.len().saturating_sub(suffix.len())).unwrap_or(&name).to_string(),
                ip: srv.and_then(|(host, _)| records.a.get(host)).copied().unwrap_or(from),
                port: srv.map(|(_, port)| *port).unwrap_or(0),
                txt: txt.unwrap_or_default(),
            })
        })
        .collect()
}

/// Whether an instance has the TXT values asked (`{"md": "Hue Bridge"}`), keys in any case.
pub fn txt_matches(service: &Service, wanted: &std::collections::BTreeMap<String, String>) -> bool {
    wanted.iter().all(|(k, v)| service.txt.get(&k.to_ascii_lowercase()).is_some_and(|got| got.trim_end_matches('\0').trim() == v))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hap() -> Records {
        Records { services: vec![full("_hap._tcp")], ..Default::default() }
    }

    /// An answer as a Legrand gateway gives it: the service, its address and description, with
    /// names compressed.
    fn answer() -> Vec<u8> {
        let mut m = vec![0, 0, 0x84, 0, 0, 0, 0, 4, 0, 0, 0, 0];
        // PTR _hap._tcp.local → Module Control._hap._tcp.local
        let service_at = m.len();
        for l in ["_hap", "_tcp", "local"] {
            m.push(l.len() as u8);
            m.extend_from_slice(l.as_bytes());
        }
        m.push(0);
        m.extend_from_slice(&[0, 12, 0, 1, 0, 0, 0, 120]);
        let instance = b"Module Control";
        m.extend_from_slice(&((instance.len() + 3) as u16).to_be_bytes());
        let instance_at = m.len();
        m.push(instance.len() as u8);
        m.extend_from_slice(instance);
        m.extend_from_slice(&[0xc0, service_at as u8]);
        // SRV → Module-Control.local:5001
        m.extend_from_slice(&[0xc0, instance_at as u8, 0, 33, 0x80, 1, 0, 0, 0, 120]);
        let host = b"Module-Control";
        m.extend_from_slice(&((6 + 1 + host.len() + 7) as u16).to_be_bytes());
        m.extend_from_slice(&[0, 0, 0, 0, 0x13, 0x89]);
        let host_at = m.len();
        m.push(host.len() as u8);
        m.extend_from_slice(host);
        m.extend_from_slice(&[5]);
        m.extend_from_slice(b"local");
        m.push(0);
        // TXT
        m.extend_from_slice(&[0xc0, instance_at as u8, 0, 16, 0x80, 1, 0, 0, 0, 120]);
        let txt: Vec<&[u8]> = vec![b"id=A1:B8:D6:5C:39:A6", b"md=Legrand Gateway", b"sf=1", b"ci=2", b"ff=1"];
        let len: usize = txt.iter().map(|t| t.len() + 1).sum();
        m.extend_from_slice(&(len as u16).to_be_bytes());
        for t in txt {
            m.push(t.len() as u8);
            m.extend_from_slice(t);
        }
        // A
        m.extend_from_slice(&[0xc0, host_at as u8, 0, 1, 0x80, 1, 0, 0, 0, 120, 0, 4, 192, 168, 86, 25]);
        m
    }

    /// A binary TXT value (a Thread border router's `omr`) is kept as sent, and an IPv6 address read.
    #[test]
    fn keeps_binary_txt_values_and_ipv6_addresses() {
        let mut m = answer();
        let host_at = m.windows(15).position(|w| w == b"\x0eModule-Control").unwrap();
        m[7] += 2;
        let omr: &[u8] = &[b'o', b'm', b'r', b'=', 0x40, 0xfd, 0x0a, 0x5b, 0x94, 0x1f, 0x67, 0x00, 0x01];
        let instance_at = m.windows(15).position(|w| w == b"\x0eModule Control").unwrap();
        m.extend_from_slice(&[0xc0, instance_at as u8, 0, 16, 0x80, 1, 0, 0, 0, 120, 0, omr.len() as u8 + 1, omr.len() as u8]);
        m.extend_from_slice(omr);
        m.extend_from_slice(&[0xc0, host_at as u8, 0, 28, 0x80, 1, 0, 0, 0, 120, 0, 16]);
        m.extend_from_slice(&"fe80::90da:72ff:fef6:c188".parse::<Ipv6Addr>().unwrap().octets());
        let mut records = hap();
        read(&m, &mut records, None).unwrap();
        assert_eq!(records.txt_bytes["module control._hap._tcp.local"]["omr"], omr[4..]);
        assert_eq!(records.aaaa["module-control.local"], ["fe80::90da:72ff:fef6:c188".parse::<Ipv6Addr>().unwrap()]);
    }

    /// What only the group said is added, with its address; what was already answered is kept once.
    #[test]
    fn an_instance_heard_on_the_group_is_added_once() {
        let mut said = hap();
        read(&answer(), &mut said, Some([192, 168, 86, 25].into())).unwrap();
        let mut records = hap();
        records.add(said);
        let service = found(&records).remove(0);
        assert_eq!((service.name.as_str(), service.ip, service.port), ("Module Control", [192, 168, 86, 25].into(), 5001));
        assert_eq!(service.txt["md"], "Legrand Gateway");
        let mut again = hap();
        read(&answer(), &mut again, Some([192, 168, 86, 25].into())).unwrap();
        records.add(again);
        assert_eq!(found(&records).len(), 1);
    }

    #[test]
    fn reads_an_accessory_from_its_answer() {
        let mut records = hap();
        read(&answer(), &mut records, None).unwrap();
        assert_eq!(records.instances, vec![("Module Control._hap._tcp.local".to_string(), "_hap._tcp.local".to_string())]);
        assert_eq!(records.srv["module control._hap._tcp.local"], ("module-control.local".to_string(), 5001));
        assert_eq!(records.txt["module control._hap._tcp.local"]["md"], "Legrand Gateway");
        assert_eq!(records.a["module-control.local"], Ipv4Addr::new(192, 168, 86, 25));
        assert!(read(&[0, 1], &mut hap(), None).is_none());
        let found = found(&records);
        assert_eq!((found[0].service.as_str(), found[0].name.as_str(), found[0].port), ("_hap._tcp", "Module Control", 5001));
        assert!(txt_matches(&found[0], &[("MD".to_string(), "Legrand Gateway".to_string())].into()));
        assert!(!txt_matches(&found[0], &[("md".to_string(), "Hue Bridge".to_string())].into()));
        // A service not asked is not kept.
        let mut other = Records { services: vec![full("_hue._tcp")], ..Default::default() };
        read(&answer(), &mut other, None).unwrap();
        assert!(other.instances.is_empty());
    }

    /// The answers of a real Legrand gateway and Ecometer.
    #[test]
    fn reads_real_answers() {
        let mut records = hap();
        read(&hex::decode("000084000001000100000004045f686170045f746370056c6f63616c00000c0001c00c000c00010000000a0013104c656772616e642045636f6d65746572c00cc02d002100010000000a0019000000001389104c656772616e642045636f6d65746572c016c02d001000010000000a006a0463233d310473233d310466663d310473663d310670763d312e31146d643d4c656772616e642045636f6d65746572001469643d45383a32393a31433a38353a35463a4533136e615f746b6e3d3832326430333039343135370463693d320b73683d2f344f4d46673d3dc052000100010000000a0004c0a8561cc052001c00010000000a0010fe80000000000000020474fffe1266b6").unwrap(), &mut records, None).unwrap();
        read(&hex::decode("000084000001000100000004045f686170045f746370056c6f63616c00000c0001c00c000c00010000000a00110e4d6f64756c6520436f6e74726f6cc00cc02d002100010000000a00170000000013890e4d6f64756c6520436f6e74726f6cc016c02d001000010000000a006d0663233d3131390673233d3134360466663d310473663d310670763d312e31136d643d4c656772616e642047617465776179001469643d41313a42383a44363a35433a33393a4136136e615f746b6e3d3231616636383761316332330463693d320b73683d6276347064673d3dc050000100010000000a0004c0a85619c050001c00010000000a0010fe80000000000000020474fffe4351ec").unwrap(), &mut records, None).unwrap();
        println!("{:?} {:?} {:?} {:?}", records.instances, records.srv, records.txt, records.a);
        assert_eq!(records.instances.len(), 2);
        assert_eq!(records.a.len(), 2);
    }

    /// A device's announce of its TXT alone (what an eWeLink switch sends when it is turned on).
    fn txt_alone(instance: &str, service: &str, txt: &[&str]) -> Vec<u8> {
        let mut m = vec![0, 0, 0x84, 0, 0, 0, 0, 1, 0, 0, 0, 0];
        for l in instance.split('.').chain(service.split('.')).chain(["local"]) {
            m.push(l.len() as u8);
            m.extend_from_slice(l.as_bytes());
        }
        m.push(0);
        m.extend_from_slice(&[0, 16, 0x80, 1, 0, 0, 0, 120]);
        let len: usize = txt.iter().map(|t| t.len() + 1).sum();
        m.extend_from_slice(&(len as u16).to_be_bytes());
        for t in txt {
            m.push(t.len() as u8);
            m.extend_from_slice(t.as_bytes());
        }
        m
    }

    #[test]
    fn hears_the_instances_of_a_service_in_an_announce() {
        let from = Ipv4Addr::new(192, 168, 1, 40);
        let found = heard(&answer(), from, "_hap._tcp");
        assert_eq!(found.len(), 1);
        assert_eq!((found[0].name.as_str(), found[0].ip, found[0].port), ("Module Control", Ipv4Addr::new(192, 168, 86, 25), 5001));
        // The TXT alone: the sender's address, the values as they are (only the keys lowercase).
        let found = heard(&txt_alone("eWeLink_1000abcdef", "_ewelink._tcp", &["id=1000abcdef", "data1=AbC+/=", "seq=7"]), from, "_ewelink._tcp");
        assert_eq!(found.len(), 1);
        assert_eq!((found[0].name.as_str(), found[0].ip, found[0].port), ("ewelink_1000abcdef", from, 0));
        assert_eq!(found[0].txt["data1"], "AbC+/=");
        // Another service, or noise: nothing.
        assert!(heard(&answer(), from, "_ewelink._tcp").is_empty());
        assert!(heard(&[1, 2, 3], from, "_hap._tcp").is_empty());
    }

    #[test]
    fn asks_in_dns_format() {
        let q = query(&[("_hap._tcp.local", PTR)]);
        assert_eq!(&q[..6], &[0, 0, 0, 0, 0, 1]);
        assert_eq!(&q[12..17], b"\x04_hap");
        assert_eq!(&q[q.len() - 4..], &[0, 12, 0, 1]);
    }
}
