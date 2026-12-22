//! How the client reaches Telegram where its servers' own addresses are blocked, without a VPN's tunnel.
//!
//! The client connects to a small relay of ours on this PC ([`Relay`]), which carries each connection on by the
//! first [`Route`] that answers:
//! - the system proxy, when Windows has one on (a VPN app in its proxy mode: programs that open plain sockets, as
//!   the client does, don't go through it by themselves);
//! - Telegram's own web entrance: the WebSocket servers web.telegram.org talks to, over TLS;
//! - the servers' own addresses.
//!
//! Nobody else's server is used, and what goes through is encrypted by Telegram's protocol from this PC to
//! Telegram whichever way it takes. The relay only listens on this PC, asks for a password made anew each run, and
//! only connects to Telegram's servers.

use std::collections::HashMap;
use std::io::{Error, ErrorKind, Result};
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use grammers_crypto::ObfuscatedCipher;
use rustls::pki_types::ServerName;
use serde::Serialize;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::time::timeout;
use tokio_rustls::TlsConnector;
use tokio_tungstenite::WebSocketStream;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;

/// A way to Telegram's servers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Route {
    /// Windows' system proxy.
    SystemProxy,
    /// Telegram's WebSocket servers.
    Web,
    /// The same, the TLS greeting not naming the server (some networks block by that name).
    WebUnnamed,
    /// The servers' own addresses.
    Direct,
}

const CONNECT: Duration = Duration::from_secs(4);
/// How long a new connection may take to answer, after which its route counts as not working.
const FIRST_ANSWER: Duration = Duration::from_secs(6);
/// The client pings each minute and Telegram answers: this long without a byte and the connection is dead.
const SILENCE: Duration = Duration::from_secs(150);

/// Telegram's WebSocket server for data centres 2 and 4, as its name gives it: used as it is where the name can't
/// be looked up. The certificate is checked all the same.
const WEB_ADDRESS: IpAddr = IpAddr::V4(Ipv4Addr::new(149, 154, 167, 220));

/// Which data centre has this address; none, not one of Telegram's.
pub type CentreOf = Arc<dyn Fn(SocketAddr) -> Option<i32> + Send + Sync>;
pub type Told = Arc<dyn Fn(i32, std::result::Result<Route, String>) + Send + Sync>;

struct Shared {
    password: String,
    centre_of: CentreOf,
    /// Told of each connection: its data centre and the route it took, or why there was none.
    told: Told,
    /// The route each data centre last answered by: tried first.
    good: Mutex<HashMap<i32, Route>>,
    /// Whether the system proxy may be used.
    proxied: bool,
    tls: Arc<rustls::ClientConfig>,
    tls_unnamed: Arc<rustls::ClientConfig>,
}

pub struct Relay {
    /// What the client is given as its proxy.
    pub url: String,
}

impl Relay {
    /// Starts it on the current runtime; it runs as long as that does.
    ///
    /// `REUZPLAY_TELEGRAM_NO_PROXY` set (development): as with the VPN off, whatever Windows' settings say.
    pub async fn start(centre_of: CentreOf, told: Told) -> Result<Self> {
        Self::start_with(centre_of, told, std::env::var_os("REUZPLAY_TELEGRAM_NO_PROXY").is_none()).await
    }

    async fn start_with(centre_of: CentreOf, told: Told, proxied: bool) -> Result<Self> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await?;
        let mut secret = [0u8; 16];
        fill(&mut secret)?;
        let password: String = secret.iter().map(|byte| format!("{byte:02x}")).collect();
        let url = format!("socks5://reuzplay:{password}@{}", listener.local_addr()?);
        let shared = Arc::new(Shared {
            password,
            centre_of,
            told,
            good: Mutex::default(),
            proxied,
            tls: Arc::new(tls(true)?),
            tls_unnamed: Arc::new(tls(false)?),
        });
        tokio::spawn(async move {
            loop {
                match listener.accept().await {
                    Ok((client, _)) => {
                        let shared = Arc::clone(&shared);
                        tokio::spawn(async move {
                            let _ = serve(client, &shared).await;
                        });
                    }
                    Err(_) => tokio::time::sleep(Duration::from_millis(200)).await,
                }
            }
        });
        Ok(Self { url })
    }
}

fn fill(bytes: &mut [u8]) -> Result<()> {
    getrandom::fill(bytes).map_err(|error| Error::other(error.to_string()))
}

fn tls(named: bool) -> Result<rustls::ClientConfig> {
    let roots = rustls::RootCertStore { roots: webpki_roots::TLS_SERVER_ROOTS.to_vec() };
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let mut config = rustls::ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(Error::other)?
        .with_root_certificates(roots)
        .with_no_client_auth();
    config.enable_sni = named;
    Ok(config)
}

/// One connection of the client's, from its SOCKS5 request to its end.
async fn serve(mut client: TcpStream, shared: &Shared) -> Result<()> {
    let _ = client.set_nodelay(true);
    let target = timeout(CONNECT, accept(&mut client, &shared.password)).await.map_err(|_| ErrorKind::TimedOut)??;
    let Some(centre) = (shared.centre_of)(target) else {
        client.write_all(&[5, 2, 0, 1, 0, 0, 0, 0, 0, 0]).await?;
        return Err(ErrorKind::PermissionDenied.into());
    };
    let (route, line) = match connect(shared, centre, target).await {
        Ok(found) => found,
        Err(why) => {
            (shared.told)(centre, Err(why));
            client.write_all(&[5, 4, 0, 1, 0, 0, 0, 0, 0, 0]).await?;
            return Err(ErrorKind::HostUnreachable.into());
        }
    };
    client.write_all(&[5, 0, 0, 1, 0, 0, 0, 0, 0, 0]).await?;
    (shared.told)(centre, Ok(route));
    carry(client, line, centre).await
}

/// The client's SOCKS5 greeting, its password and where it wants to go.
async fn accept(client: &mut TcpStream, password: &str) -> Result<SocketAddr> {
    let refuse = || Error::from(ErrorKind::PermissionDenied);
    let mut two = [0u8; 2];
    client.read_exact(&mut two).await?;
    let mut methods = vec![0u8; two[1] as usize];
    client.read_exact(&mut methods).await?;
    if two[0] != 5 || !methods.contains(&2) {
        client.write_all(&[5, 0xff]).await?;
        return Err(refuse());
    }
    client.write_all(&[5, 2]).await?;
    client.read_exact(&mut two).await?;
    let mut name = vec![0u8; two[1] as usize];
    client.read_exact(&mut name).await?;
    let length = client.read_u8().await?;
    let mut given = vec![0u8; length as usize];
    client.read_exact(&mut given).await?;
    if given != password.as_bytes() {
        client.write_all(&[1, 1]).await?;
        return Err(refuse());
    }
    client.write_all(&[1, 0]).await?;
    let mut request = [0u8; 4];
    client.read_exact(&mut request).await?;
    let ip: IpAddr = match (request[1], request[3]) {
        (1, 1) => {
            let mut ip = [0u8; 4];
            client.read_exact(&mut ip).await?;
            ip.into()
        }
        (1, 4) => {
            let mut ip = [0u8; 16];
            client.read_exact(&mut ip).await?;
            ip.into()
        }
        _ => return Err(refuse()),
    };
    Ok(SocketAddr::new(ip, client.read_u16().await?))
}

trait Io: AsyncRead + AsyncWrite + Send + Unpin {}
impl<T: AsyncRead + AsyncWrite + Send + Unpin> Io for T {}

/// A connection to Telegram.
enum Line {
    Plain(Box<dyn Io>),
    Web(Box<WebSocketStream<tokio_rustls::client::TlsStream<TcpStream>>>),
}

/// The first route that answers, and a connection by it; or what was wrong with each.
async fn connect(shared: &Shared, centre: i32, target: SocketAddr) -> std::result::Result<(Route, Line), String> {
    let proxy = shared.proxied.then(system_proxy).flatten();
    let last = shared.good.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).get(&centre).copied();
    let mut wrong = Vec::new();
    for route in order(proxy.is_some(), last) {
        match open_checked(shared, route, proxy.as_ref(), centre, target).await {
            Ok(line) => {
                shared.good.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).insert(centre, route);
                return Ok((route, line));
            }
            Err(error) => wrong.push(format!("{route:?}: {error}")),
        }
    }
    Err(wrong.join("; "))
}

/// The routes to try, in order: the one that last worked, then the proxy the player has on, Telegram's web
/// entrance, the servers themselves (last: where they're blocked, trying them only takes time).
fn order(proxy: bool, last: Option<Route>) -> Vec<Route> {
    let mut routes = vec![Route::SystemProxy, Route::Web, Route::WebUnnamed, Route::Direct];
    routes.retain(|route| proxy || *route != Route::SystemProxy);
    routes.sort_by_key(|route| Some(*route) != last);
    routes
}

/// A connection by `route`, once Telegram has answered on another by it: a blocked connection often opens and then
/// stays silent.
async fn open_checked(
    shared: &Shared,
    route: Route,
    proxy: Option<&Proxy>,
    centre: i32,
    target: SocketAddr,
) -> Result<Line> {
    let mut line = open(shared, route, proxy, centre, target).await?;
    timeout(FIRST_ANSWER, answers(&mut line, centre))
        .await
        .map_err(|_| Error::new(ErrorKind::TimedOut, "opened, but silent"))??;
    open(shared, route, proxy, centre, target).await
}

async fn open(shared: &Shared, route: Route, proxy: Option<&Proxy>, centre: i32, target: SocketAddr) -> Result<Line> {
    // The web entrance's handshakes are a few round trips more.
    let limit = if matches!(route, Route::Direct) { CONNECT } else { CONNECT * 2 };
    let opening = async {
        Ok(match route {
            Route::Direct => Line::Plain(Box::new(dial(target).await?)),
            Route::SystemProxy => {
                let proxy = proxy.ok_or(ErrorKind::NotFound)?;
                Line::Plain(Box::new(through(proxy, target).await?))
            }
            Route::Web | Route::WebUnnamed => web(shared, centre, route == Route::Web).await?,
        })
    };
    timeout(limit, opening).await.map_err(|_| Error::new(ErrorKind::TimedOut, "no connection"))?
}

async fn dial(address: SocketAddr) -> Result<TcpStream> {
    let stream = timeout(CONNECT, TcpStream::connect(address)).await.map_err(|_| ErrorKind::TimedOut)??;
    let _ = stream.set_nodelay(true);
    Ok(stream)
}

/// The data centre's WebSocket server.
async fn web(shared: &Shared, centre: i32, named: bool) -> Result<Line> {
    let host = format!("kws{centre}.web.telegram.org");
    let known = matches!(centre, 2 | 4).then(|| SocketAddr::new(WEB_ADDRESS, 443));
    let address = match known {
        Some(address) => address,
        None => tokio::net::lookup_host((host.as_str(), 443))
            .await?
            .find(SocketAddr::is_ipv4)
            .ok_or(ErrorKind::HostUnreachable)?,
    };
    let stream = dial(address).await?;
    // Not told which server is meant, it shows the certificate of telegram.org's own names.
    let (config, name) =
        if named { (&shared.tls, host.clone()) } else { (&shared.tls_unnamed, "web.telegram.org".to_owned()) };
    let name = ServerName::try_from(name).map_err(Error::other)?;
    let stream = TlsConnector::from(Arc::clone(config)).connect(name, stream).await?;
    let mut request = format!("wss://{host}/apiws").into_client_request().map_err(Error::other)?;
    request
        .headers_mut()
        .insert("Sec-WebSocket-Protocol", tokio_tungstenite::tungstenite::http::HeaderValue::from_static("binary"));
    let (socket, _) = tokio_tungstenite::client_async(request, stream).await.map_err(Error::other)?;
    Ok(Line::Web(Box::new(socket)))
}

/// Windows' system proxy, as its settings write it.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Proxy {
    address: String,
    socks: bool,
}

/// `127.0.0.1:2080` (for everything) or `http=…;https=…;socks=…`.
fn parse_proxy(text: &str) -> Option<Proxy> {
    let clean = |address: &str| {
        let address = address.trim().trim_end_matches('/');
        let address = address.split_once("://").map_or(address, |(_, rest)| rest);
        address.contains(':').then(|| address.to_owned())
    };
    if !text.contains('=') {
        let socks = text.trim().starts_with("socks");
        return clean(text).map(|address| Proxy { address, socks });
    }
    let named = |wanted: &str| {
        text.split(';').filter_map(|part| part.split_once('=')).find(|(name, _)| name.trim() == wanted).map(|(_, to)| to)
    };
    named("https")
        .and_then(clean)
        .map(|address| Proxy { address, socks: false })
        .or_else(|| named("socks").and_then(clean).map(|address| Proxy { address, socks: true }))
}

#[cfg(windows)]
fn system_proxy() -> Option<Proxy> {
    let key = windows_registry::CURRENT_USER
        .open(r"Software\Microsoft\Windows\CurrentVersion\Internet Settings")
        .ok()?;
    if key.get_u32("ProxyEnable").ok()? == 0 {
        return None;
    }
    parse_proxy(&key.get_string("ProxyServer").ok()?)
}

#[cfg(not(windows))]
fn system_proxy() -> Option<Proxy> {
    None
}

/// A connection to `target` through `proxy`.
async fn through(proxy: &Proxy, target: SocketAddr) -> Result<TcpStream> {
    let mut stream =
        timeout(CONNECT, TcpStream::connect(&proxy.address)).await.map_err(|_| ErrorKind::TimedOut)??;
    let _ = stream.set_nodelay(true);
    if proxy.socks {
        stream.write_all(&[5, 1, 0]).await?;
        let mut two = [0u8; 2];
        stream.read_exact(&mut two).await?;
        if two != [5, 0] {
            return Err(Error::other("the proxy wants a password"));
        }
        let mut request = vec![5, 1, 0];
        match target.ip() {
            IpAddr::V4(ip) => {
                request.push(1);
                request.extend(ip.octets());
            }
            IpAddr::V6(ip) => {
                request.push(4);
                request.extend(ip.octets());
            }
        }
        request.extend(target.port().to_be_bytes());
        stream.write_all(&request).await?;
        let mut answer = [0u8; 4];
        stream.read_exact(&mut answer).await?;
        let rest = match answer[3] {
            1 => 6,
            4 => 18,
            3 => stream.read_u8().await? as usize + 2,
            _ => return Err(ErrorKind::InvalidData.into()),
        };
        stream.read_exact(&mut vec![0u8; rest]).await?;
        if answer[1] != 0 {
            return Err(Error::other("the proxy refused"));
        }
        return Ok(stream);
    }
    stream.write_all(format!("CONNECT {target} HTTP/1.1\r\nHost: {target}\r\n\r\n").as_bytes()).await?;
    let mut answer = Vec::new();
    // A byte at a time: what follows the blank line is Telegram's.
    while !answer.ends_with(b"\r\n\r\n") {
        if answer.len() > 8192 {
            return Err(ErrorKind::InvalidData.into());
        }
        answer.push(stream.read_u8().await?);
    }
    let accepted = answer.split(|byte| *byte == b' ').nth(1).is_some_and(|code| code.starts_with(b"2"));
    if accepted { Ok(stream) } else { Err(Error::other("the proxy refused")) }
}

/// Telegram's transport obfuscation (core.telegram.org/mtproto/mtproto-transports#transport-obfuscation), which its
/// WebSocket servers ask for, over the abridged transport the client speaks: the 64 bytes a connection starts with,
/// and the cipher for the rest.
fn obfuscation(centre: i32) -> Result<([u8; 64], ObfuscatedCipher)> {
    let mut head = [0u8; 64];
    loop {
        fill(&mut head)?;
        if plausible(&head) {
            break;
        }
    }
    head[56..60].copy_from_slice(&[0xef; 4]);
    head[60..62].copy_from_slice(&(centre as i16).to_le_bytes());
    let mut cipher = ObfuscatedCipher::new(&head);
    let mut hidden = head;
    cipher.encrypt(&mut hidden);
    head[56..64].copy_from_slice(&hidden[56..64]);
    Ok((head, cipher))
}

/// The start mustn't read as another protocol's or transport's.
fn plausible(head: &[u8; 64]) -> bool {
    let first: [u8; 4] = [head[0], head[1], head[2], head[3]];
    let taken = [*b"HEAD", *b"POST", *b"GET ", *b"OPTI", [0x16, 3, 1, 2], [0xdd; 4], [0xee; 4]];
    head[0] != 0xef && head[4..8] != [0; 4] && !taken.contains(&first)
}

/// Asks Telegram for the first step of a new key (`req_pq_multi`, which says nothing of the account) and waits for
/// a byte back.
async fn answers(line: &mut Line, centre: i32) -> Result<()> {
    let (head, mut cipher) = obfuscation(centre)?;
    let mut nonce = [0u8; 16];
    fill(&mut nonce)?;
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
    let mut packet = vec![10u8]; // 40 bytes, in fours
    packet.extend([0u8; 8]);
    packet.extend(((now.as_secs() << 32) | (u64::from(now.subsec_nanos()) & !3)).to_le_bytes());
    packet.extend(20u32.to_le_bytes());
    packet.extend(0xbe7e_8ef1_u32.to_le_bytes());
    packet.extend(nonce);
    cipher.encrypt(&mut packet);
    let closed = || Error::new(ErrorKind::UnexpectedEof, "closed at once");
    match line {
        Line::Plain(stream) => {
            stream.write_all(&[&head[..], &packet].concat()).await?;
            stream.read_u8().await?;
        }
        Line::Web(socket) => {
            socket.feed(Message::binary(head.to_vec())).await.map_err(Error::other)?;
            socket.send(Message::binary(packet)).await.map_err(Error::other)?;
            loop {
                match socket.next().await.ok_or_else(closed)?.map_err(Error::other)? {
                    Message::Binary(_) => break,
                    Message::Close(_) => return Err(closed()),
                    _ => {}
                }
            }
        }
    }
    Ok(())
}

/// How long the abridged transport's first packet in `bytes` is, its length's own bytes with it; none, not all of
/// it is there yet.
fn packet_length(bytes: &[u8]) -> Option<usize> {
    let whole = match *bytes.first()? {
        0x7f => {
            let length = bytes.get(1..4)?;
            4 + 4 * (length[0] as usize | (length[1] as usize) << 8 | (length[2] as usize) << 16)
        }
        length => 1 + 4 * (length & 0x7f) as usize,
    };
    (bytes.len() >= whole).then_some(whole)
}

/// Carries the client's connection until either side ends it. The client speaks the plain abridged transport; on the
/// line it's obfuscated. Telegram's WebSocket servers take one packet a message, so packets are kept whole.
async fn carry(client: TcpStream, line: Line, centre: i32) -> Result<()> {
    let (head, cipher) = obfuscation(centre)?;
    // The two directions' keystreams are apart, but the cipher keeps both.
    let cipher = Mutex::new(cipher);
    let cipher = &cipher;
    let hide = |bytes: &mut [u8]| cipher.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).encrypt(bytes);
    let show = |bytes: &mut [u8]| cipher.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).decrypt(bytes);
    let (mut from_client, mut to_client) = client.into_split();
    let mut packets = Packets::default();
    let quiet = |heard: bool| if heard { SILENCE } else { FIRST_ANSWER * 2 };
    match line {
        Line::Plain(stream) => {
            let (mut from_line, mut to_line) = tokio::io::split(stream);
            let up = async {
                to_line.write_all(&head).await?;
                while let Some(mut packet) = packets.next(&mut from_client).await? {
                    hide(&mut packet);
                    to_line.write_all(&packet).await?;
                }
                Result::Ok(())
            };
            let down = async {
                let mut buffer = vec![0u8; 32 * 1024];
                let mut heard = false;
                loop {
                    let read = timeout(quiet(heard), from_line.read(&mut buffer)).await.map_err(|_| ErrorKind::TimedOut)??;
                    if read == 0 {
                        return Result::Ok(());
                    }
                    heard = true;
                    show(&mut buffer[..read]);
                    to_client.write_all(&buffer[..read]).await?;
                }
            };
            tokio::select! { ended = up => ended, ended = down => ended }
        }
        Line::Web(socket) => {
            let (mut to_line, mut from_line) = socket.split();
            let up = async {
                to_line.send(Message::binary(head.to_vec())).await.map_err(Error::other)?;
                while let Some(mut packet) = packets.next(&mut from_client).await? {
                    hide(&mut packet);
                    to_line.send(Message::binary(packet)).await.map_err(Error::other)?;
                }
                Result::Ok(())
            };
            let down = async {
                let mut heard = false;
                loop {
                    let message = timeout(quiet(heard), from_line.next()).await.map_err(|_| ErrorKind::TimedOut)?;
                    match message {
                        Some(Ok(Message::Binary(bytes))) => {
                            heard = true;
                            let mut bytes = bytes.to_vec();
                            show(&mut bytes);
                            to_client.write_all(&bytes).await?;
                        }
                        Some(Ok(Message::Close(_))) | None => return Result::Ok(()),
                        Some(Ok(_)) => {}
                        Some(Err(error)) => return Err(Error::other(error)),
                    }
                }
            };
            tokio::select! { ended = up => ended, ended = down => ended }
        }
    }
}

/// The client's packets, whole, however its bytes come.
#[derive(Default)]
struct Packets {
    bytes: Vec<u8>,
    started: bool,
}

impl Packets {
    async fn next(&mut self, from: &mut (impl AsyncRead + Unpin)) -> Result<Option<Vec<u8>>> {
        loop {
            // The abridged transport's mark, once: the obfuscation's head says it on the line.
            if !self.started && !self.bytes.is_empty() {
                if self.bytes.remove(0) != 0xef {
                    return Err(ErrorKind::InvalidData.into());
                }
                self.started = true;
            }
            if let Some(length) = packet_length(&self.bytes) {
                return Ok(Some(self.bytes.drain(..length).collect()));
            }
            if from.read_buf(&mut self.bytes).await? == 0 {
                return Ok(None);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_system_proxy_as_windows_writes_it() {
        let http = |address: &str| Some(Proxy { address: address.into(), socks: false });
        assert_eq!(parse_proxy("127.0.0.1:2080"), http("127.0.0.1:2080"));
        assert_eq!(parse_proxy("http://127.0.0.1:2080/"), http("127.0.0.1:2080"));
        assert_eq!(parse_proxy("http=a:1;https=b:2;socks=c:3"), http("b:2"));
        assert_eq!(parse_proxy("socks=c:3"), Some(Proxy { address: "c:3".into(), socks: true }));
        assert_eq!(parse_proxy("socks5://c:3"), Some(Proxy { address: "c:3".into(), socks: true }));
        assert_eq!(parse_proxy(""), None);
        assert_eq!(parse_proxy("ftp=a:1"), None);
    }

    #[test]
    fn what_last_worked_is_tried_first_and_no_proxy_when_theres_none() {
        assert_eq!(order(true, None), [Route::SystemProxy, Route::Web, Route::WebUnnamed, Route::Direct]);
        assert_eq!(order(true, Some(Route::Web)), [Route::Web, Route::SystemProxy, Route::WebUnnamed, Route::Direct]);
        // The VPN closed: its proxy isn't tried even if it worked last.
        assert_eq!(order(false, Some(Route::SystemProxy)), [Route::Web, Route::WebUnnamed, Route::Direct]);
    }

    #[test]
    fn packets_are_whole_however_the_bytes_come() {
        let runtime = tokio::runtime::Builder::new_current_thread().build().unwrap();
        runtime.block_on(async {
            let long = [&[0x7f, 200, 0, 0][..], &[7; 800]].concat();
            let sent = [&[0xef][..], &[1, 1, 2, 3, 4], &long].concat();
            // Three bytes at a time.
            let (mut client, mut relay) = tokio::io::duplex(3);
            let writing = async {
                client.write_all(&sent).await.unwrap();
                drop(client);
            };
            let reading = async {
                let mut packets = Packets::default();
                assert_eq!(packets.next(&mut relay).await.unwrap().unwrap(), [1, 1, 2, 3, 4]);
                assert_eq!(packets.next(&mut relay).await.unwrap().unwrap(), long);
                assert_eq!(packets.next(&mut relay).await.unwrap(), None);
            };
            tokio::join!(writing, reading);
        });
    }

    /// The client itself, through the relay, as with the VPN off: a new key made with Telegram and a request answered.
    /// No account is used.
    #[test]
    #[ignore = "goes to Telegram's servers"]
    fn the_client_reaches_telegram_without_the_proxy() {
        use grammers_client::{Client, InvocationError};
        use grammers_mtproto::transport::Abridged;
        use grammers_mtsender::{ConnectionParams, SenderPool};
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        runtime.block_on(async {
            let relay = Relay::start_with(
                Arc::new(|address| (address.port() == 443).then_some(2)),
                Arc::new(|centre, reached| println!("centre {centre}: {reached:?}")),
                false,
            )
            .await
            .unwrap();
            let params = ConnectionParams {
                proxy_url: Some(relay.url),
                transport: Box::new(|| Box::new(Abridged::new())),
                ..ConnectionParams::default()
            };
            let session = Arc::new(grammers_session::storages::MemorySession::default());
            let pool = SenderPool::with_configuration(session, 1, params);
            let client = Client::new(pool.handle.clone());
            tokio::spawn(pool.runner.run());
            let answer = timeout(Duration::from_secs(40), client.is_authorized()).await.expect("an answer");
            println!("{answer:?}");
            assert!(matches!(answer, Ok(false) | Err(InvocationError::Rpc(_))));
        });
    }

    /// Each route, against Telegram itself, from this PC: `cargo test -p westplay-telegram routes -- --ignored --nocapture`.
    #[test]
    #[ignore = "goes to Telegram's servers"]
    fn the_routes_that_work_here() {
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        runtime.block_on(async {
            let shared = Arc::new(Shared {
                password: String::new(),
                centre_of: Arc::new(|_| None),
                told: Arc::new(|_, _| {}),
                good: Mutex::default(),
                proxied: true,
                tls: Arc::new(tls(true).unwrap()),
                tls_unnamed: Arc::new(tls(false).unwrap()),
            });
            let centres = ["149.154.175.53", "149.154.167.41", "149.154.175.100", "149.154.167.91", "91.108.56.145"];
            let mut tries = Vec::new();
            for (at, address) in centres.iter().enumerate() {
                let target = SocketAddr::new(address.parse().unwrap(), 443);
                for route in [Route::SystemProxy, Route::Web, Route::WebUnnamed, Route::Direct] {
                    let shared = Arc::clone(&shared);
                    tries.push(tokio::spawn(async move {
                        let start = std::time::Instant::now();
                        let centre = at as i32 + 1;
                        let line = open_checked(&shared, route, system_proxy().as_ref(), centre, target).await;
                        let said = line.map(|_| "works".to_owned()).unwrap_or_else(|error| error.to_string());
                        println!("centre {centre} {route:?}: {said} ({} ms)", start.elapsed().as_millis());
                    }));
                }
            }
            for one in tries {
                one.await.unwrap();
            }
        });
    }
}
