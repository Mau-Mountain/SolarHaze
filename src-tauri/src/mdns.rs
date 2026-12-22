use socket2::{Domain, Protocol, Socket, Type};
use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4};
use tokio::net::UdpSocket;
use tokio::sync::oneshot;
use tokio::time::{interval, Duration};

pub const MDNS_HOSTNAME: &str = "solarhaze.local";
const MDNS_ADDR: Ipv4Addr = Ipv4Addr::new(224, 0, 0, 251);
const MDNS_PORT: u16 = 5353;

/// Inicia un anunciador y respondedor mDNS (RFC 6762) puro en Rust para resolver
/// `solarhaze.local` -> `lan_ip` en iOS, Android 12+, Windows y macOS dentro de la misma red Wi-Fi.
pub fn spawn_mdns_responder(
    lan_ip: Ipv4Addr,
    http_port: u16,
) -> Result<oneshot::Sender<()>, String> {
    let sock = Socket::new(Domain::IPV4, Type::DGRAM, Some(Protocol::UDP))
        .map_err(|e| format!("mDNS socket create error: {e}"))?;
    sock.set_reuse_address(true)
        .map_err(|e| format!("mDNS SO_REUSEADDR error: {e}"))?;
    #[cfg(unix)]
    {
        // Permite coexistir con avahi-daemon en Linux Mint / Ubuntu sin error EADDRINUSE
        let _ = sock.set_reuse_port(true);
    }

    let bind_addr = SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, MDNS_PORT);
    sock.bind(&bind_addr.into())
        .map_err(|e| format!("mDNS bind 5353 error: {e}"))?;

    // Unirse al grupo multicast mDNS en la interfaz LAN real (y fallback unspecified)
    let _ = sock.join_multicast_v4(&MDNS_ADDR, &lan_ip);
    let _ = sock.join_multicast_v4(&MDNS_ADDR, &Ipv4Addr::UNSPECIFIED);
    let _ = sock.set_multicast_if_v4(&lan_ip);
    let _ = sock.set_multicast_ttl_v4(255);
    let _ = sock.set_multicast_loop_v4(true);
    sock.set_nonblocking(true)
        .map_err(|e| format!("mDNS nonblocking error: {e}"))?;

    let std_udp: std::net::UdpSocket = sock.into();
    let udp = UdpSocket::from_std(std_udp).map_err(|e| format!("mDNS tokio udp error: {e}"))?;

    let (tx, mut rx) = oneshot::channel::<()>();
    let mcast_dest = SocketAddr::V4(SocketAddrV4::new(MDNS_ADDR, MDNS_PORT));

    tokio::spawn(async move {
        let announce_pkt = build_a_response(0, None, lan_ip, 120, true);
        let srv_pkt = build_http_service_announce(lan_ip, http_port, 120);

        // Anuncios proactivos iniciales (RFC 6762 §8.3)
        let _ = udp.send_to(&announce_pkt, mcast_dest).await;
        let _ = udp.send_to(&srv_pkt, mcast_dest).await;

        let mut buf = [0u8; 1500];
        let mut refresh_tick = interval(Duration::from_secs(55));
        refresh_tick.tick().await; // descartar tick inmediato

        // Re-anuncio rápido al segundo 1 para asegurar caché en routers lentos
        let udp_init_pkt = announce_pkt.clone();
        let mut first_burst = Some(Box::pin(tokio::time::sleep(Duration::from_millis(1200))));

        loop {
            tokio::select! {
                _ = &mut rx => {
                    // Paquete de despedida TTL=0 (RFC 6762 §10.1)
                    let goodbye = build_a_response(0, None, lan_ip, 0, true);
                    let _ = udp.send_to(&goodbye, mcast_dest).await;
                    break;
                }
                _ = async {
                    if let Some(ref mut f) = first_burst {
                        f.await;
                    } else {
                        std::future::pending::<()>().await;
                    }
                } => {
                    first_burst = None;
                    let _ = udp.send_to(&udp_init_pkt, mcast_dest).await;
                }
                _ = refresh_tick.tick() => {
                    let _ = udp.send_to(&announce_pkt, mcast_dest).await;
                }
                res = udp.recv_from(&mut buf) => {
                    let Ok((len, src)) = res else { continue };
                    if len < 12 { continue; }
                    let pkt = &buf[..len];
                    // Solo atender consultas (QR bit == 0)
                    let flags = u16::from_be_bytes([pkt[2], pkt[3]]);
                    if (flags & 0x8000) != 0 {
                        continue;
                    }
                    let tx_id = u16::from_be_bytes([pkt[0], pkt[1]]);
                    let qdcount = u16::from_be_bytes([pkt[4], pkt[5]]);
                    if qdcount == 0 || qdcount > 32 {
                        continue;
                    }

                    if let Some((qtype, unicast_requested, raw_question)) =
                        find_solarhaze_question(pkt, qdcount)
                    {
                        let is_legacy = src.port() != MDNS_PORT;
                        if qtype == 1 || qtype == 255 {
                            // Consulta A o ANY -> responder con dirección IPv4 real
                            if is_legacy {
                                let resp = build_a_response(tx_id, Some(&raw_question), lan_ip, 10, false);
                                let _ = udp.send_to(&resp, src).await;
                            } else {
                                let resp = build_a_response(0, None, lan_ip, 120, true);
                                if unicast_requested {
                                    let _ = udp.send_to(&resp, src).await;
                                }
                                let _ = udp.send_to(&resp, mcast_dest).await;
                            }
                        } else if qtype == 28 {
                            // Consulta AAAA (IPv6) -> responder NSEC indicando que solo existe A (evita demora de 5s en iOS/Android!)
                            let nsec = build_aaaa_negative_with_a(
                                if is_legacy { tx_id } else { 0 },
                                if is_legacy { Some(&raw_question) } else { None },
                                lan_ip,
                            );
                            if is_legacy || unicast_requested {
                                let _ = udp.send_to(&nsec, src).await;
                            } else {
                                let _ = udp.send_to(&nsec, mcast_dest).await;
                            }
                        }
                    }
                }
            }
        }
    });

    Ok(tx)
}

fn find_solarhaze_question(pkt: &[u8], qdcount: u16) -> Option<(u16, bool, Vec<u8>)> {
    let mut offset = 12usize;
    for _ in 0..qdcount {
        let q_start = offset;
        let (name, next_off) = read_dns_name(pkt, offset)?;
        if next_off + 4 > pkt.len() {
            return None;
        }
        let qtype = u16::from_be_bytes([pkt[next_off], pkt[next_off + 1]]);
        let qclass = u16::from_be_bytes([pkt[next_off + 2], pkt[next_off + 3]]);
        let q_end = next_off + 4;
        offset = q_end;

        let lower = name.to_ascii_lowercase();
        if lower == MDNS_HOSTNAME || lower == "solarhaze.local." {
            let unicast = (qclass & 0x8000) != 0;
            return Some((qtype, unicast, pkt[q_start..q_end].to_vec()));
        }
    }
    None
}

fn read_dns_name(pkt: &[u8], start: usize) -> Option<(String, usize)> {
    let mut labels = Vec::new();
    let mut pos = start;
    let mut jumped = false;
    let mut end_pos = start;
    let mut guard = 0usize;

    loop {
        if pos >= pkt.len() || guard > 64 {
            return None;
        }
        guard += 1;
        let len = pkt[pos];
        if len == 0 {
            if !jumped {
                end_pos = pos + 1;
            }
            break;
        }
        if (len & 0xC0) == 0xC0 {
            if pos + 1 >= pkt.len() {
                return None;
            }
            let ptr = (((len & 0x3F) as usize) << 8) | (pkt[pos + 1] as usize);
            if !jumped {
                end_pos = pos + 2;
                jumped = true;
            }
            pos = ptr;
            continue;
        }
        let l = len as usize;
        if pos + 1 + l > pkt.len() {
            return None;
        }
        let label = std::str::from_utf8(&pkt[pos + 1..pos + 1 + l]).ok()?;
        labels.push(label.to_string());
        pos += 1 + l;
    }

    Some((labels.join("."), end_pos))
}

fn push_dns_name(out: &mut Vec<u8>, name: &str) {
    for part in name.trim_end_matches('.').split('.') {
        if part.is_empty() {
            continue;
        }
        let b = part.as_bytes();
        out.push(b.len() as u8);
        out.extend_from_slice(b);
    }
    out.push(0);
}

fn build_a_response(
    tx_id: u16,
    question: Option<&[u8]>,
    ip: Ipv4Addr,
    ttl: u32,
    cache_flush: bool,
) -> Vec<u8> {
    let mut out = Vec::with_capacity(96);
    out.extend_from_slice(&tx_id.to_be_bytes());
    out.extend_from_slice(&0x8400u16.to_be_bytes()); // QR=1, AA=1
    let qdcount: u16 = if question.is_some() { 1 } else { 0 };
    out.extend_from_slice(&qdcount.to_be_bytes());
    out.extend_from_slice(&1u16.to_be_bytes()); // ANCOUNT=1
    out.extend_from_slice(&0u16.to_be_bytes()); // NSCOUNT=0
    out.extend_from_slice(&0u16.to_be_bytes()); // ARCOUNT=0

    if let Some(q) = question {
        out.extend_from_slice(q);
    }

    push_dns_name(&mut out, MDNS_HOSTNAME);
    out.extend_from_slice(&1u16.to_be_bytes()); // TYPE A
    let class: u16 = if cache_flush { 0x8001 } else { 0x0001 };
    out.extend_from_slice(&class.to_be_bytes());
    out.extend_from_slice(&ttl.to_be_bytes());
    out.extend_from_slice(&4u16.to_be_bytes());
    out.extend_from_slice(&ip.octets());
    out
}

/// Responde a consultas AAAA con registro NSEC (solo existe tipo A) + registro A en Additional.
fn build_aaaa_negative_with_a(tx_id: u16, question: Option<&[u8]>, ip: Ipv4Addr) -> Vec<u8> {
    let mut out = Vec::with_capacity(128);
    out.extend_from_slice(&tx_id.to_be_bytes());
    out.extend_from_slice(&0x8400u16.to_be_bytes());
    let qdcount: u16 = if question.is_some() { 1 } else { 0 };
    out.extend_from_slice(&qdcount.to_be_bytes());
    out.extend_from_slice(&0u16.to_be_bytes()); // ANCOUNT=0 (no AAAA)
    out.extend_from_slice(&0u16.to_be_bytes()); // NSCOUNT=0
    out.extend_from_slice(&2u16.to_be_bytes()); // ARCOUNT=2 (NSEC + A)

    if let Some(q) = question {
        out.extend_from_slice(q);
    }

    // NSEC record: next domain = solarhaze.local, bitmap = Type 1 (A) -> [0, 1, 0x40]
    let mut nsec_rdata = Vec::new();
    push_dns_name(&mut nsec_rdata, MDNS_HOSTNAME);
    nsec_rdata.extend_from_slice(&[0u8, 1u8, 0x40u8]);

    push_dns_name(&mut out, MDNS_HOSTNAME);
    out.extend_from_slice(&47u16.to_be_bytes()); // TYPE NSEC
    out.extend_from_slice(&0x8001u16.to_be_bytes());
    out.extend_from_slice(&120u32.to_be_bytes());
    out.extend_from_slice(&(nsec_rdata.len() as u16).to_be_bytes());
    out.extend_from_slice(&nsec_rdata);

    // Additional A record
    push_dns_name(&mut out, MDNS_HOSTNAME);
    out.extend_from_slice(&1u16.to_be_bytes());
    out.extend_from_slice(&0x8001u16.to_be_bytes());
    out.extend_from_slice(&120u32.to_be_bytes());
    out.extend_from_slice(&4u16.to_be_bytes());
    out.extend_from_slice(&ip.octets());
    out
}

/// Anuncio ligero de servicio Bonjour `_http._tcp.local.` apuntando a `solarhaze.local:<port>`.
fn build_http_service_announce(ip: Ipv4Addr, port: u16, ttl: u32) -> Vec<u8> {
    let svc_type = "_http._tcp.local";
    let svc_inst = "SolarHaze._http._tcp.local";
    let mut out = Vec::with_capacity(220);
    out.extend_from_slice(&0u16.to_be_bytes());
    out.extend_from_slice(&0x8400u16.to_be_bytes());
    out.extend_from_slice(&0u16.to_be_bytes());
    out.extend_from_slice(&3u16.to_be_bytes()); // PTR + SRV + A
    out.extend_from_slice(&0u16.to_be_bytes());
    out.extend_from_slice(&0u16.to_be_bytes());

    // 1. PTR _http._tcp.local -> SolarHaze._http._tcp.local
    let mut ptr_rdata = Vec::new();
    push_dns_name(&mut ptr_rdata, svc_inst);
    push_dns_name(&mut out, svc_type);
    out.extend_from_slice(&12u16.to_be_bytes()); // PTR
    out.extend_from_slice(&0x0001u16.to_be_bytes());
    out.extend_from_slice(&ttl.to_be_bytes());
    out.extend_from_slice(&(ptr_rdata.len() as u16).to_be_bytes());
    out.extend_from_slice(&ptr_rdata);

    // 2. SRV SolarHaze._http._tcp.local -> solarhaze.local:<port>
    let mut srv_rdata = Vec::new();
    srv_rdata.extend_from_slice(&0u16.to_be_bytes()); // priority
    srv_rdata.extend_from_slice(&0u16.to_be_bytes()); // weight
    srv_rdata.extend_from_slice(&port.to_be_bytes());
    push_dns_name(&mut srv_rdata, MDNS_HOSTNAME);
    push_dns_name(&mut out, svc_inst);
    out.extend_from_slice(&33u16.to_be_bytes()); // SRV
    out.extend_from_slice(&0x8001u16.to_be_bytes());
    out.extend_from_slice(&ttl.to_be_bytes());
    out.extend_from_slice(&(srv_rdata.len() as u16).to_be_bytes());
    out.extend_from_slice(&srv_rdata);

    // 3. A solarhaze.local -> ip
    push_dns_name(&mut out, MDNS_HOSTNAME);
    out.extend_from_slice(&1u16.to_be_bytes());
    out.extend_from_slice(&0x8001u16.to_be_bytes());
    out.extend_from_slice(&ttl.to_be_bytes());
    out.extend_from_slice(&4u16.to_be_bytes());
    out.extend_from_slice(&ip.octets());
    out
}
