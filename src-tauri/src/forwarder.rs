//! Loopback forwarder for HTTPS proxies that need Basic credentials.
//!
//! Chromium cannot carry proxy credentials on the command line and Codex
//! cannot answer a 407 challenge. This module listens on `127.0.0.1` only and
//! accepts unauthenticated HTTP proxy requests, then opens its own TLS
//! connection to the real proxy and adds `Proxy-Authorization`.
//!
//! Design rules:
//! - The upstream is dialled directly, never through any other proxy.
//! - Every upstream failure becomes an error reply. There is no direct-connect
//!   fallback, so a broken proxy can never expose the real IP.
//! - Upstream 407 is reported as 502, otherwise Chromium would show its own
//!   credential dialog.
//! - Credentials live only in this process; they are never logged or put into
//!   command lines or environment variables.

use std::collections::HashMap;
use std::io;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use base64::Engine;
use tokio::io::{copy_bidirectional, AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::runtime::{Builder, Runtime};
use tokio::time::timeout;
use url::Url;

use crate::logger::AppLogger;
use crate::types::{CodexProxyConfig, ProxyProtocol};

const MAX_HEAD_BYTES: usize = 64 * 1024;
const UPSTREAM_TIMEOUT: Duration = Duration::from_secs(10);
const HEAD_TIMEOUT: Duration = Duration::from_secs(15);

trait Duplex: AsyncRead + AsyncWrite + Unpin + Send {}
impl<T: AsyncRead + AsyncWrite + Unpin + Send> Duplex for T {}
type BoxedStream = Box<dyn Duplex>;

#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Upstream {
    pub host: String,
    pub port: u16,
    pub username: String,
    pub password: String,
    /// Always true in production; tests use a plain-TCP fake upstream.
    pub tls: bool,
}

impl Upstream {
    fn authorization(&self) -> String {
        let raw = format!("{}:{}", self.username, self.password);
        format!(
            "Basic {}",
            base64::engine::general_purpose::STANDARD.encode(raw)
        )
    }
}

/// Owns the forwarder runtime and one loopback listener per distinct upstream.
/// Listeners are reused, so an already running Codex keeps working when the
/// user presses "test" again with the same settings.
pub struct ForwarderHub {
    runtime: Runtime,
    running: Mutex<HashMap<Upstream, u16>>,
}

impl ForwarderHub {
    pub fn new() -> Self {
        let runtime = Builder::new_multi_thread()
            .worker_threads(2)
            .thread_name("proxy-forwarder")
            .enable_all()
            .build()
            .expect("无法创建本机转发器运行时");
        Self {
            runtime,
            running: Mutex::new(HashMap::new()),
        }
    }

    /// Returns the loopback port and whether a new listener was started.
    pub fn ensure(&self, upstream: &Upstream) -> Result<(u16, bool), String> {
        let mut running = self
            .running
            .lock()
            .map_err(|_| "本机转发器状态异常。".to_string())?;
        if let Some(port) = running.get(upstream) {
            return Ok((*port, false));
        }
        let listener = std::net::TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
            .map_err(|error| format!("无法启动本机转发器：{error}"))?;
        listener
            .set_nonblocking(true)
            .map_err(|error| format!("无法启动本机转发器：{error}"))?;
        let port = listener
            .local_addr()
            .map_err(|error| format!("无法启动本机转发器：{error}"))?
            .port();
        let _guard = self.runtime.enter();
        let listener = TcpListener::from_std(listener)
            .map_err(|error| format!("无法启动本机转发器：{error}"))?;
        self.runtime
            .spawn(accept_loop(listener, Arc::new(upstream.clone())));
        running.insert(upstream.clone(), port);
        Ok((port, true))
    }
}

impl Default for ForwarderHub {
    fn default() -> Self {
        Self::new()
    }
}

/// Turns the user's config into the one the rest of the launcher consumes.
/// For `HttpsAuth` this starts (or reuses) the forwarder and returns a plain
/// local HTTP proxy config without credentials. Other protocols pass through.
pub fn resolve(
    hub: &ForwarderHub,
    config: &CodexProxyConfig,
    logger: &AppLogger,
) -> Result<CodexProxyConfig, String> {
    if config.protocol != ProxyProtocol::HttpsAuth {
        return Ok(config.clone());
    }
    crate::core::validate_config(config)?;
    let upstream = Upstream {
        host: config.host.trim().trim_matches(['[', ']']).to_string(),
        port: config.port,
        username: config.username.clone(),
        password: config.password.clone(),
        tls: true,
    };
    let (port, started) = hub.ensure(&upstream)?;
    if started {
        logger.log(
            "INFO",
            "已启动本机认证代理转发器。",
            Some(&format!(
                "127.0.0.1:{port} -> https://{}:{}",
                upstream.host, upstream.port
            )),
        );
    }
    let mut effective = config.clone();
    effective.protocol = ProxyProtocol::Http;
    effective.host = "127.0.0.1".into();
    effective.port = port;
    effective.username.clear();
    effective.password.clear();
    Ok(effective)
}

async fn accept_loop(listener: TcpListener, upstream: Arc<Upstream>) {
    loop {
        match listener.accept().await {
            Ok((client, _)) => {
                let upstream = upstream.clone();
                tokio::spawn(async move {
                    let _ = handle(client, upstream).await;
                });
            }
            Err(_) => tokio::time::sleep(Duration::from_millis(100)).await,
        }
    }
}

async fn handle(mut client: TcpStream, upstream: Arc<Upstream>) -> io::Result<()> {
    client.set_nodelay(true).ok();
    let Ok(Ok((head, rest))) = timeout(HEAD_TIMEOUT, read_head(&mut client)).await else {
        return Ok(());
    };
    let text = String::from_utf8_lossy(&head).into_owned();
    let mut lines = text.split("\r\n");
    let request_line = lines.next().unwrap_or_default();
    let mut parts = request_line.split(' ');
    let (Some(method), Some(target), Some(_version)) = (parts.next(), parts.next(), parts.next())
    else {
        return reply(&mut client, 400, "Bad Request").await;
    };

    if method.eq_ignore_ascii_case("CONNECT") {
        let Some(authority) = valid_authority(target) else {
            return reply(&mut client, 400, "Bad CONNECT target").await;
        };
        match open_tunnel(&upstream, authority).await {
            Ok((mut remote, leftover)) => {
                client
                    .write_all(b"HTTP/1.1 200 Connection Established\r\n\r\n")
                    .await?;
                if !leftover.is_empty() {
                    client.write_all(&leftover).await?;
                }
                if !rest.is_empty() {
                    remote.write_all(&rest).await?;
                }
                copy_bidirectional(&mut client, &mut remote)
                    .await
                    .map(|_| ())
            }
            Err(message) => reply(&mut client, 502, &message).await,
        }
    } else {
        // Plain HTTP proxying. Only absolute http:// targets are accepted;
        // anything else (for example a web page poking at 127.0.0.1) is refused.
        let valid =
            Url::parse(target).is_ok_and(|url| url.scheme() == "http" && url.host_str().is_some());
        if !valid {
            return reply(&mut client, 400, "Absolute http:// URI required").await;
        }
        let mut forwarded = format!("{request_line}\r\n");
        for line in lines.filter(|line| !line.is_empty()) {
            let name = line.split(':').next().unwrap_or_default().trim();
            if ["proxy-authorization", "proxy-connection", "connection"]
                .iter()
                .any(|blocked| name.eq_ignore_ascii_case(blocked))
            {
                continue;
            }
            forwarded.push_str(line);
            forwarded.push_str("\r\n");
        }
        forwarded.push_str(&format!(
            "Proxy-Authorization: {}\r\nConnection: close\r\n\r\n",
            upstream.authorization()
        ));
        match connect_upstream(&upstream).await {
            Ok(mut remote) => {
                remote.write_all(forwarded.as_bytes()).await?;
                if !rest.is_empty() {
                    remote.write_all(&rest).await?;
                }
                copy_bidirectional(&mut client, &mut remote)
                    .await
                    .map(|_| ())
            }
            Err(message) => reply(&mut client, 502, &message).await,
        }
    }
}

async fn open_tunnel(
    upstream: &Upstream,
    authority: &str,
) -> Result<(BoxedStream, Vec<u8>), String> {
    let mut remote = connect_upstream(upstream).await?;
    let request = format!(
        "CONNECT {authority} HTTP/1.1\r\nHost: {authority}\r\nProxy-Authorization: {}\r\n\r\n",
        upstream.authorization()
    );
    remote
        .write_all(request.as_bytes())
        .await
        .map_err(|error| format!("Upstream write failed: {error}"))?;
    let (head, leftover) = timeout(HEAD_TIMEOUT, read_head(&mut remote))
        .await
        .map_err(|_| "Upstream proxy response timed out".to_string())?
        .map_err(|error| format!("Upstream proxy closed connection: {error}"))?;
    let text = String::from_utf8_lossy(&head);
    let code = text
        .lines()
        .next()
        .and_then(|line| line.split(' ').nth(1))
        .and_then(|value| value.parse::<u16>().ok())
        .unwrap_or(0);
    match code {
        200..=299 => Ok((remote, leftover)),
        407 => Err("Upstream proxy auth failed (407)".into()),
        0 => Err("Upstream proxy sent an invalid response".into()),
        other => Err(format!("Upstream proxy refused CONNECT ({other})")),
    }
}

async fn connect_upstream(upstream: &Upstream) -> Result<BoxedStream, String> {
    let address = resolve_address(upstream).await?;
    let tcp = timeout(UPSTREAM_TIMEOUT, TcpStream::connect(address))
        .await
        .map_err(|_| "Upstream connect timed out".to_string())?
        .map_err(|error| format!("Upstream connect failed: {error}"))?;
    tcp.set_nodelay(true).ok();
    if !upstream.tls {
        return Ok(Box::new(tcp));
    }
    let connector =
        native_tls::TlsConnector::new().map_err(|error| format!("TLS init failed: {error}"))?;
    let tls = timeout(
        UPSTREAM_TIMEOUT,
        tokio_native_tls::TlsConnector::from(connector).connect(&upstream.host, tcp),
    )
    .await
    .map_err(|_| "Upstream TLS handshake timed out".to_string())?
    .map_err(|error| format!("Upstream TLS failed: {error}"))?;
    Ok(Box::new(tls))
}

async fn resolve_address(upstream: &Upstream) -> Result<SocketAddr, String> {
    if let Ok(ip) = upstream.host.parse::<IpAddr>() {
        return Ok(SocketAddr::new(ip, upstream.port));
    }
    // sslip.io names embed their IPv4 address. Using it skips DNS entirely, so
    // a local resolver (for example Clash fake-ip) cannot redirect the hop.
    if let Some(ip) = sslip_address(&upstream.host) {
        return Ok(SocketAddr::new(IpAddr::V4(ip), upstream.port));
    }
    let addresses = tokio::net::lookup_host((upstream.host.as_str(), upstream.port))
        .await
        .map_err(|error| format!("Upstream DNS failed: {error}"))?;
    let mut saw_fake = false;
    for address in addresses {
        if is_fake_ip(address.ip()) {
            saw_fake = true;
            continue;
        }
        return Ok(address);
    }
    Err(if saw_fake {
        "Upstream host resolved to a fake-ip address (198.18.0.0/15); add a DIRECT rule for it"
            .into()
    } else {
        "Upstream DNS returned no address".into()
    })
}

fn sslip_address(host: &str) -> Option<Ipv4Addr> {
    let prefix = host.to_ascii_lowercase();
    let prefix = prefix.strip_suffix(".sslip.io")?;
    let dotted = prefix.replace('-', ".");
    let labels = dotted.split('.').collect::<Vec<_>>();
    if labels.len() < 4 {
        return None;
    }
    labels[labels.len() - 4..].join(".").parse().ok()
}

fn is_fake_ip(ip: IpAddr) -> bool {
    matches!(ip, IpAddr::V4(v4) if v4.octets()[0] == 198 && matches!(v4.octets()[1], 18 | 19))
}

fn valid_authority(value: &str) -> Option<&str> {
    let (host, port) = value.rsplit_once(':')?;
    let host_ok = !host.is_empty()
        && host.len() <= 255
        && host
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "-._[]:".contains(c));
    let port_ok = port.parse::<u16>().is_ok_and(|port| port != 0);
    (host_ok && port_ok).then_some(value)
}

async fn read_head(stream: &mut (impl AsyncRead + Unpin)) -> io::Result<(Vec<u8>, Vec<u8>)> {
    let mut buffer = Vec::with_capacity(1024);
    let mut chunk = [0_u8; 4096];
    loop {
        let read = stream.read(&mut chunk).await?;
        if read == 0 {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        let search_from = buffer.len().saturating_sub(3);
        buffer.extend_from_slice(&chunk[..read]);
        if let Some(position) = buffer[search_from..]
            .windows(4)
            .position(|window| window == b"\r\n\r\n")
        {
            let end = search_from + position + 4;
            let rest = buffer.split_off(end);
            return Ok((buffer, rest));
        }
        if buffer.len() > MAX_HEAD_BYTES {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "head too large"));
        }
    }
}

async fn reply(client: &mut TcpStream, status: u16, message: &str) -> io::Result<()> {
    // The message goes into the status line, so keep it printable ASCII.
    let message = message
        .chars()
        .filter(|c| c.is_ascii() && !c.is_ascii_control())
        .collect::<String>();
    client
        .write_all(
            format!(
                "HTTP/1.1 {status} {message}\r\nConnection: close\r\nContent-Length: 0\r\n\r\n"
            )
            .as_bytes(),
        )
        .await?;
    client.shutdown().await
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex as StdMutex;

    #[derive(Clone, Copy)]
    enum Mode {
        Accept,
        Deny407,
    }

    /// Fake upstream proxy over plain TCP. Records the head it receives.
    fn spawn_fake_upstream(runtime: &Runtime, mode: Mode, seen: Arc<StdMutex<Vec<String>>>) -> u16 {
        let listener = runtime
            .block_on(TcpListener::bind((Ipv4Addr::LOCALHOST, 0)))
            .unwrap();
        let port = listener.local_addr().unwrap().port();
        runtime.spawn(async move {
            while let Ok((mut stream, _)) = listener.accept().await {
                let seen = seen.clone();
                tokio::spawn(async move {
                    let Ok((head, rest)) = read_head(&mut stream).await else {
                        return;
                    };
                    seen.lock()
                        .unwrap()
                        .push(String::from_utf8_lossy(&head).into_owned());
                    match mode {
                        Mode::Deny407 => {
                            let _ = stream
                                .write_all(b"HTTP/1.1 407 Proxy Authentication Required\r\n\r\n")
                                .await;
                        }
                        Mode::Accept => {
                            let head_text = String::from_utf8_lossy(&head).into_owned();
                            if head_text.starts_with("CONNECT") {
                                let _ = stream.write_all(b"HTTP/1.1 200 OK\r\n\r\n").await;
                                let _ = rest;
                                let mut buffer = [0_u8; 256];
                                while let Ok(read) = stream.read(&mut buffer).await {
                                    if read == 0 || stream.write_all(&buffer[..read]).await.is_err()
                                    {
                                        break;
                                    }
                                }
                            } else {
                                let _ = stream
                                    .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok")
                                    .await;
                            }
                        }
                    }
                });
            }
        });
        port
    }

    fn upstream(port: u16) -> Upstream {
        Upstream {
            host: "127.0.0.1".into(),
            port,
            username: "bitbrowser".into(),
            password: "s3cret".into(),
            tls: false,
        }
    }

    fn client_exchange(runtime: &Runtime, port: u16, request: &str) -> String {
        runtime.block_on(async {
            let mut stream = TcpStream::connect((Ipv4Addr::LOCALHOST, port))
                .await
                .unwrap();
            stream.write_all(request.as_bytes()).await.unwrap();
            let (head, _) = read_head(&mut stream).await.unwrap();
            String::from_utf8_lossy(&head).into_owned()
        })
    }

    fn expected_auth() -> String {
        format!(
            "Proxy-Authorization: Basic {}",
            base64::engine::general_purpose::STANDARD.encode("bitbrowser:s3cret")
        )
    }

    #[test]
    fn connect_adds_credentials_and_relays_bytes() {
        let runtime = Runtime::new().unwrap();
        let seen = Arc::new(StdMutex::new(Vec::new()));
        let upstream_port = spawn_fake_upstream(&runtime, Mode::Accept, seen.clone());
        let hub = ForwarderHub::new();
        let (port, started) = hub.ensure(&upstream(upstream_port)).unwrap();
        assert!(started);
        assert_eq!(hub.ensure(&upstream(upstream_port)).unwrap(), (port, false));

        runtime.block_on(async {
            let mut stream = TcpStream::connect((Ipv4Addr::LOCALHOST, port))
                .await
                .unwrap();
            stream
                .write_all(b"CONNECT example.com:443 HTTP/1.1\r\nHost: example.com:443\r\n\r\n")
                .await
                .unwrap();
            let (head, _) = read_head(&mut stream).await.unwrap();
            assert!(String::from_utf8_lossy(&head).starts_with("HTTP/1.1 200"));
            stream.write_all(b"hello").await.unwrap();
            let mut echoed = [0_u8; 5];
            stream.read_exact(&mut echoed).await.unwrap();
            assert_eq!(&echoed, b"hello");
        });

        let recorded = seen.lock().unwrap();
        assert!(recorded[0].starts_with("CONNECT example.com:443 HTTP/1.1"));
        assert!(recorded[0].contains(&expected_auth()));
    }

    #[test]
    fn upstream_407_is_reported_as_502_without_fallback() {
        let runtime = Runtime::new().unwrap();
        let seen = Arc::new(StdMutex::new(Vec::new()));
        let upstream_port = spawn_fake_upstream(&runtime, Mode::Deny407, seen);
        let hub = ForwarderHub::new();
        let (port, _) = hub.ensure(&upstream(upstream_port)).unwrap();
        let response = client_exchange(
            &runtime,
            port,
            "CONNECT example.com:443 HTTP/1.1\r\nHost: example.com:443\r\n\r\n",
        );
        assert!(response.starts_with("HTTP/1.1 502 "), "{response}");
        assert!(response.contains("auth failed"));
        assert!(!response.contains("s3cret"));
    }

    #[test]
    fn unreachable_upstream_never_connects_directly() {
        let runtime = Runtime::new().unwrap();
        // Reserve then free a port so nothing listens on it.
        let dead_port = std::net::TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
            .unwrap()
            .local_addr()
            .unwrap()
            .port();
        let hub = ForwarderHub::new();
        let (port, _) = hub.ensure(&upstream(dead_port)).unwrap();
        let response = client_exchange(&runtime, port, "CONNECT example.com:443 HTTP/1.1\r\n\r\n");
        assert!(response.starts_with("HTTP/1.1 502 "), "{response}");
    }

    #[test]
    fn plain_http_is_forwarded_with_credentials_and_origin_form_is_refused() {
        let runtime = Runtime::new().unwrap();
        let seen = Arc::new(StdMutex::new(Vec::new()));
        let upstream_port = spawn_fake_upstream(&runtime, Mode::Accept, seen.clone());
        let hub = ForwarderHub::new();
        let (port, _) = hub.ensure(&upstream(upstream_port)).unwrap();

        let response = client_exchange(
            &runtime,
            port,
            "GET http://example.com/a HTTP/1.1\r\nHost: example.com\r\nProxy-Authorization: Basic ZXZpbDpldmls\r\nProxy-Connection: keep-alive\r\n\r\n",
        );
        assert!(response.starts_with("HTTP/1.1 200"), "{response}");
        {
            let recorded = seen.lock().unwrap();
            assert!(recorded[0].starts_with("GET http://example.com/a HTTP/1.1"));
            assert!(recorded[0].contains(&expected_auth()));
            assert!(!recorded[0].contains("ZXZpbDpldmls"));
            assert!(recorded[0].contains("Connection: close"));
        }

        let refused = client_exchange(
            &runtime,
            port,
            "GET /probe HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n",
        );
        assert!(refused.starts_with("HTTP/1.1 400 "), "{refused}");
        assert_eq!(seen.lock().unwrap().len(), 1);
    }

    #[test]
    fn rejects_malformed_connect_targets() {
        assert_eq!(valid_authority("example.com:443"), Some("example.com:443"));
        assert_eq!(valid_authority("[::1]:443"), Some("[::1]:443"));
        assert_eq!(valid_authority("example.com"), None);
        assert_eq!(valid_authority("example.com:0"), None);
        assert_eq!(valid_authority("a b:443"), None);
        assert_eq!(valid_authority("a\r\nX:1:443"), None);
    }

    #[test]
    fn sslip_hosts_resolve_without_dns() {
        assert_eq!(
            sslip_address("210.16.121.210.sslip.io"),
            Some(Ipv4Addr::new(210, 16, 121, 210))
        );
        assert_eq!(
            sslip_address("210-16-121-210.sslip.io"),
            Some(Ipv4Addr::new(210, 16, 121, 210))
        );
        assert_eq!(sslip_address("example.com"), None);
        assert!(is_fake_ip("198.18.0.5".parse().unwrap()));
        assert!(!is_fake_ip("210.16.121.210".parse().unwrap()));
    }

    #[test]
    fn resolve_returns_credential_free_loopback_config() {
        let hub = ForwarderHub::new();
        let logger = AppLogger::new(&std::env::temp_dir().join("codex-proxy-forwarder-test"));
        let mut config = CodexProxyConfig {
            protocol: ProxyProtocol::HttpsAuth,
            host: "210.16.121.210.sslip.io".into(),
            port: 443,
            username: "bitbrowser".into(),
            password: "s3cret".into(),
            ..CodexProxyConfig::default()
        };
        let effective = resolve(&hub, &config, &logger).unwrap();
        assert_eq!(effective.protocol, ProxyProtocol::Http);
        assert_eq!(effective.host, "127.0.0.1");
        assert!(effective.password.is_empty() && effective.username.is_empty());
        assert!(effective.port > 0 && effective.port != 443);

        config.password.clear();
        assert!(resolve(&hub, &config, &logger).is_err());
    }

    /// Manual check against a real proxy:
    /// CODEX_TEST_PROXY_HOST/PORT/USER/PASS=... cargo test real_upstream -- --ignored --nocapture
    #[test]
    #[ignore]
    fn real_upstream_end_to_end() {
        let var = |name: &str, default: &str| std::env::var(name).unwrap_or(default.into());
        let hub = ForwarderHub::new();
        let logger = AppLogger::new(&std::env::temp_dir().join("codex-proxy-forwarder-test"));
        let config = CodexProxyConfig {
            protocol: ProxyProtocol::HttpsAuth,
            host: var("CODEX_TEST_PROXY_HOST", "210.16.121.210.sslip.io"),
            port: var("CODEX_TEST_PROXY_PORT", "443").parse().unwrap(),
            username: var("CODEX_TEST_PROXY_USER", "bitbrowser"),
            password: var("CODEX_TEST_PROXY_PASS", "wrong-password"),
            ..CodexProxyConfig::default()
        };
        let effective = resolve(&hub, &config, &logger).unwrap();
        let result = crate::proxy::test(&effective, &logger);
        println!("{result:?}");
        assert!(
            result.success
                || result.message.contains("407")
                || result.message.contains("auth failed"),
            "{}",
            result.message
        );
    }
}
