//! What the network answers, measured for the modules (interface 1.16): whether the devices of an
//! address are there (`host.ping`) and how fast a service of the Internet sends or takes data
//! (`host.throughput`). The bytes of a measure never enter the module: only its result does.

use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, SocketAddrV4};
use std::sync::atomic::{AtomicU16, AtomicU64, Ordering};
use std::sync::{Arc, LazyLock, Mutex};
use std::time::{Duration, Instant};

/// Addresses asked in one call at most.
pub const MAX_TARGETS: usize = 32;

/// Whether an address answered.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Pong {
    /// The time of its echo (ms); none when it sent none.
    pub ms: Option<f32>,
    /// It is there: it sent an echo, or it still answers for its address on the local network (a
    /// phone asleep sends no echo, its Wi-Fi does answer).
    pub present: bool,
}

/// When each address was last asked. The kernel then asks the network whether that address still
/// exists and forgets it after a few seconds without an answer: what it still knows of it at the
/// next question is recent.
static ASKED: LazyLock<Mutex<HashMap<Ipv4Addr, Instant>>> = LazyLock::new(Default::default);

/// How old the last question must be for the table of neighbours to speak of it: long enough for
/// the kernel to have given up on an address nobody holds, short enough not to be an old memory.
const NEIGHBOUR_AFTER: Duration = Duration::from_secs(12);
const NEIGHBOUR_UNTIL: Duration = Duration::from_secs(180);

/// The addresses the table of neighbours of Linux (`/proc/net/arp`) holds as complete.
fn neighbours(table: &str) -> Vec<Ipv4Addr> {
    table
        .lines()
        .skip(1)
        .filter_map(|line| {
            let f: Vec<&str> = line.split_whitespace().collect();
            let flags = u32::from_str_radix(f.get(2)?.trim_start_matches("0x"), 16).ok()?;
            (flags & 0x2 != 0 && *f.get(3)? != "00:00:00:00:00:00").then(|| f[0].parse().ok()).flatten()
        })
        .collect()
}

/// The checksum of an ICMP message.
fn checksum(data: &[u8]) -> u16 {
    let mut sum: u32 = data.chunks(2).map(|c| u32::from(u16::from_be_bytes([c[0], c.get(1).copied().unwrap_or(0)]))).sum();
    while sum > 0xffff {
        sum = (sum & 0xffff) + (sum >> 16);
    }
    !(sum as u16)
}

/// An echo request, known by its sequence and its payload.
fn request(sequence: u16, token: &[u8; 16]) -> Vec<u8> {
    let mut p = vec![8, 0, 0, 0];
    p.extend((std::process::id() as u16).to_be_bytes());
    p.extend(sequence.to_be_bytes());
    p.extend(token);
    let sum = checksum(&p).to_be_bytes();
    p[2..4].copy_from_slice(&sum);
    p
}

/// Whether `data` is the echo of the request `token`: an ICMP message, after its IP header when the
/// system gives it (a raw socket, macOS).
fn is_echo(data: &[u8], token: &[u8; 16]) -> bool {
    let icmp = match data.first() {
        Some(b) if b >> 4 == 4 => data.get(usize::from(b & 0x0f) * 4..).unwrap_or_default(),
        _ => data,
    };
    icmp.len() >= 24 && icmp[0] == 0 && icmp[8..24] == token[..]
}

/// A socket that sends echo requests: the one any program may open (`ping_group_range`), else a
/// raw one (root in a container). None when this server may open neither.
fn icmp_socket() -> Result<Option<tokio::net::UdpSocket>, String> {
    use socket2::{Domain, Protocol, Socket, Type};
    let open = |kind| Socket::new(Domain::IPV4, kind, Some(Protocol::ICMPV4));
    let Ok(socket) = open(Type::DGRAM).or_else(|_| open(Type::RAW)) else { return Ok(None) };
    socket.set_nonblocking(true).map_err(|e| e.to_string())?;
    tokio::net::UdpSocket::from_std(socket.into()).map(Some).map_err(|e| e.to_string())
}

/// The port knocked at: a phone has nothing there and says so, a service of the Internet opens it.
const KNOCKED: u16 = 443;

/// Without the right to ping (a container on the network of a host that keeps it to its
/// administrator, as some NAS do), a connection tells as much: opened or refused, somebody is there.
async fn knock(ip: Ipv4Addr, port: u16, timeout: Duration) -> Option<f32> {
    let start = Instant::now();
    let there = match tokio::time::timeout(timeout, tokio::net::TcpStream::connect((ip, port))).await {
        Ok(Ok(_)) => true,
        Ok(Err(e)) => matches!(e.kind(), std::io::ErrorKind::ConnectionRefused | std::io::ErrorKind::ConnectionReset),
        Err(_) => false,
    };
    there.then(|| start.elapsed().as_secs_f32() * 1000.0)
}

/// Asks all these addresses at once, each twice within `timeout` (a lost packet is not an absence).
/// An address that is `None` (a name nobody knows now) is silent.
pub async fn ping(targets: &[Option<Ipv4Addr>], timeout: Duration) -> Result<Vec<Pong>, String> {
    let table = tokio::fs::read_to_string("/proc/net/arp").await.unwrap_or_default();
    let known = neighbours(&table);
    let asked_before: Vec<bool> = {
        let mut asked = ASKED.lock().unwrap_or_else(|e| e.into_inner());
        asked.retain(|_, at| at.elapsed() < NEIGHBOUR_UNTIL);
        let before = targets.iter().map(|t| t.and_then(|ip| asked.get(&ip)).is_some_and(|at| at.elapsed() >= NEIGHBOUR_AFTER)).collect();
        for ip in targets.iter().flatten() {
            // The time of the first question of a series is kept while it is too fresh to tell.
            let fresh = asked.get(ip).is_some_and(|at| at.elapsed() < NEIGHBOUR_AFTER);
            if !fresh {
                asked.insert(*ip, Instant::now());
            }
        }
        before
    };
    let mut out: Vec<Pong> = targets.iter().zip(asked_before).map(|(t, before)| Pong { ms: None, present: before && t.is_some_and(|ip| known.contains(&ip)) }).collect();
    if !echo(targets, &mut out, timeout).await? {
        static TOLD: std::sync::Once = std::sync::Once::new();
        TOLD.call_once(|| tracing::info!("ping is not allowed on this server: the addresses are asked by a connection instead"));
        let knocks = futures_util::future::join_all(targets.iter().map(|t| async move { knock((*t)?, KNOCKED, timeout).await })).await;
        for (p, ms) in out.iter_mut().zip(knocks).filter(|(p, ms)| p.ms.is_none() && ms.is_some()) {
            *p = Pong { ms, present: true };
        }
    }
    Ok(out)
}

/// Notes the addresses that send an echo; false when this server may not ask for one.
async fn echo(targets: &[Option<Ipv4Addr>], out: &mut [Pong], timeout: Duration) -> Result<bool, String> {
    static SEQUENCE: AtomicU16 = AtomicU16::new(0);
    let Some(socket) = icmp_socket()? else { return Ok(false) };
    let token: [u8; 16] = rand::random();
    let mut buf = [0u8; 2048];
    let end = tokio::time::Instant::now() + timeout;
    let mut refused = false;
    for half in [end - timeout / 2, end] {
        let waiting: Vec<Ipv4Addr> = targets.iter().zip(&*out).filter(|(_, p)| p.ms.is_none()).filter_map(|(t, _)| *t).collect();
        let packet = request(SEQUENCE.fetch_add(1, Ordering::Relaxed), &token);
        let sent = Instant::now();
        for ip in &waiting {
            // No route to it now (the network is down): it is silent. Refused by the system: told.
            if let Err(e) = socket.send_to(&packet, SocketAddr::V4(SocketAddrV4::new(*ip, 0))).await {
                refused |= e.kind() == std::io::ErrorKind::PermissionDenied;
            }
        }
        if refused {
            return Ok(false);
        }
        while targets.iter().zip(&*out).any(|(t, p)| t.is_some() && p.ms.is_none()) {
            let Ok(got) = tokio::time::timeout_at(half, socket.recv_from(&mut buf)).await else { break };
            let Ok((n, SocketAddr::V4(from))) = got else { continue };
            if !is_echo(&buf[..n], &token) {
                continue;
            }
            let ms = sent.elapsed().as_secs_f32() * 1000.0;
            for (_, p) in targets.iter().zip(out.iter_mut()).filter(|(t, p)| **t == Some(*from.ip()) && p.ms.is_none()) {
                *p = Pong { ms: Some(ms), present: true };
            }
        }
    }
    Ok(true)
}

/// The first IPv4 address of a list.
pub fn first_v4(addrs: &[SocketAddr]) -> Option<Ipv4Addr> {
    addrs.iter().find_map(|a| match a.ip() {
        IpAddr::V4(v4) => Some(v4),
        IpAddr::V6(v6) => v6.to_ipv4_mapped(),
    })
}

/// Connections a measure opens at once: one alone does not fill a fast line.
const STREAMS: usize = 4;
/// What a measure moves at most, whatever its time: a fast line is known sooner.
const MAX_MOVED: u64 = 250_000_000;
/// The size of each upload, sent in pieces.
const UPLOAD: u64 = 25_000_000;
const PIECE: usize = 64 << 10;

/// The speed (bit/s) of the samples (time since the start, bytes moved so far): the first third is
/// left out, while the connections open and gain speed.
fn speed(samples: &[(Duration, u64)]) -> Option<u64> {
    let (end, moved) = *samples.last()?;
    let (start, before) = samples.iter().copied().find(|(at, _)| *at >= end / 3).filter(|(at, _)| *at < end)?;
    let seconds = (end - start).as_secs_f64();
    (moved > before).then(|| ((moved - before) as f64 * 8.0 / seconds) as u64)
}

/// How fast `url` gives data (`GET`) or takes it (`POST`, when `upload`), in bits per second.
pub async fn throughput(client: reqwest::Client, url: reqwest::Url, upload: bool, lasts: Duration) -> Result<u64, String> {
    let moved = Arc::new(AtomicU64::new(0));
    let one = |client: reqwest::Client, url: reqwest::Url, moved: Arc<AtomicU64>| async move {
        loop {
            let answer = if upload {
                let counted = Arc::clone(&moved);
                let pieces = futures_util::stream::iter((0..UPLOAD.div_ceil(PIECE as u64)).map(move |i| {
                    let n = (UPLOAD - i * PIECE as u64).min(PIECE as u64);
                    counted.fetch_add(n, Ordering::Relaxed);
                    Ok::<_, std::io::Error>(&[0u8; PIECE][..n as usize])
                }));
                client.post(url.clone()).header(reqwest::header::CONTENT_LENGTH, UPLOAD).body(reqwest::Body::wrap_stream(pieces)).send().await
            } else {
                client.get(url.clone()).send().await
            };
            let mut answer = answer.and_then(|r| r.error_for_status()).map_err(|e| e.without_url().to_string())?;
            let mut empty = true;
            while let Some(chunk) = answer.chunk().await.map_err(|e| e.without_url().to_string())? {
                empty = false;
                if !upload {
                    moved.fetch_add(chunk.len() as u64, Ordering::Relaxed);
                }
            }
            if empty && !upload {
                return Err::<(), String>("throughput: an empty answer".into());
            }
        }
    };
    let mut streams = futures_util::future::try_join_all((0..STREAMS).map(|_| one(client.clone(), url.clone(), Arc::clone(&moved))));
    let start = Instant::now();
    let mut samples = vec![(Duration::ZERO, 0)];
    let mut every = tokio::time::interval(Duration::from_millis(50));
    let failed = loop {
        tokio::select! {
            r = &mut streams => break r.err(),
            _ = every.tick() => {
                samples.push((start.elapsed(), moved.load(Ordering::Relaxed)));
                if start.elapsed() >= lasts || moved.load(Ordering::Relaxed) >= MAX_MOVED {
                    break None;
                }
            }
        }
    };
    match failed {
        Some(e) => Err(e),
        None => speed(&samples).ok_or_else(|| "throughput: nothing was moved".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_echo_is_known_by_its_token_with_or_without_an_ip_header() {
        let token = [7u8; 16];
        let mut echo = request(3, &token);
        assert_eq!(checksum(&echo), 0, "the checksum of a message that has it is null");
        assert!(!is_echo(&echo, &token), "our own request is not an answer");
        echo[0] = 0;
        assert!(is_echo(&echo, &token));
        assert!(!is_echo(&echo, &[8u8; 16]), "the echo of another program");
        let mut with_header = vec![0x45u8];
        with_header.extend([0; 19]);
        with_header.extend(&echo);
        assert!(is_echo(&with_header, &token));
        assert!(!is_echo(&[], &token) && !is_echo(&[0x4f, 0], &token) && !is_echo(&echo[..20], &token));
    }

    #[test]
    fn only_a_complete_neighbour_counts() {
        let table = "IP address       HW type     Flags       HW address            Mask     Device\n\
                     192.168.1.20     0x1         0x2         aa:bb:cc:dd:ee:01     *        eth0\n\
                     192.168.1.21     0x1         0x0         00:00:00:00:00:00     *        eth0\n\
                     192.168.1.22     0x1         0x6         aa:bb:cc:dd:ee:02     *        eth0\n\
                     garbage\n";
        assert_eq!(neighbours(table), [Ipv4Addr::new(192, 168, 1, 20), Ipv4Addr::new(192, 168, 1, 22)]);
        assert!(neighbours("").is_empty());
    }

    #[test]
    fn the_speed_leaves_out_the_start() {
        let at = |ms: u64, bytes: u64| (Duration::from_millis(ms), bytes);
        // Slow for a second, then 1 MB every 100 ms: 80 Mbit/s.
        let mut samples = vec![at(0, 0), at(1000, 10_000)];
        samples.extend((1..=20).map(|i| at(1000 + i * 100, 10_000 + i * 1_000_000)));
        assert_eq!(speed(&samples), Some(80_000_000));
        assert_eq!(speed(&[]), None);
        assert_eq!(speed(&[at(0, 0)]), None);
        assert_eq!(speed(&[at(0, 0), at(500, 0), at(1000, 0)]), None, "nothing moved");
    }

    #[tokio::test]
    async fn the_machine_itself_answers_and_an_unknown_name_is_silent() {
        let got = ping(&[Some(Ipv4Addr::LOCALHOST), None], Duration::from_millis(600)).await.unwrap();
        assert!(got[0].present && got[0].ms.is_some_and(|ms| ms < 600.0));
        assert_eq!(got[1], Pong::default());
    }

    #[tokio::test]
    async fn a_connection_opened_or_refused_tells_somebody_is_there() {
        let wait = Duration::from_millis(500);
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        assert!(knock(Ipv4Addr::LOCALHOST, port, wait).await.is_some());
        drop(listener);
        assert!(knock(Ipv4Addr::LOCALHOST, port, wait).await.is_some(), "refused: there all the same");
        // An address kept for documentation: nobody has it.
        assert_eq!(knock(Ipv4Addr::new(192, 0, 2, 1), port, wait).await, None);
    }

    #[tokio::test]
    async fn a_line_is_measured_both_ways() {
        use axum::routing::{get, post};
        let app = axum::Router::new()
            .route("/down", get(|| async { vec![0u8; 1_000_000] }))
            .route("/empty", get(|| async { "" }))
            .route("/up", post(|body: axum::body::Body| async move { axum::body::to_bytes(body, usize::MAX).await.map(|b| b.len().to_string()).unwrap_or_default() }));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(async move { axum::serve(listener, app).await });
        let at = |path: &str| reqwest::Url::parse(&format!("{base}{path}")).unwrap();
        let client = reqwest::Client::new();
        let lasts = Duration::from_millis(400);
        assert!(throughput(client.clone(), at("/down"), false, lasts).await.unwrap() > 1_000_000);
        assert!(throughput(client.clone(), at("/up"), true, lasts).await.unwrap() > 1_000_000);
        assert!(throughput(client.clone(), at("/missing"), false, lasts).await.unwrap_err().contains("404"));
        assert!(throughput(client, at("/empty"), false, lasts).await.is_err(), "never a loop of empty answers");
    }
}
