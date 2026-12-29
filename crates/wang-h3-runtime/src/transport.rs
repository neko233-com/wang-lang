// Shared mature QUIC transport settings. No insecure verifier or 0-RTT.
use quinn::crypto::rustls::{HandshakeData, QuicClientConfig, QuicServerConfig};
use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer};
use std::{error::Error, fs, net::SocketAddr, sync::Arc, time::Duration};
pub type Result<T> = std::result::Result<T, Box<dyn Error + Send + Sync>>;
fn file(path: &str) -> Result<Vec<u8>> {
    let m = fs::metadata(path)?;
    if !m.is_file() || m.len() == 0 || m.len() > 16384 {
        return Err("invalid certificate/key input size".into());
    }
    let b = fs::read(path)?;
    if b.is_empty() || b.len() > 16384 {
        return Err("invalid certificate/key input size".into());
    }
    Ok(b)
}
fn transport() -> Arc<quinn::TransportConfig> {
    let mut cfg = quinn::TransportConfig::default();
    cfg.max_concurrent_bidi_streams(8u32.into())
        .max_concurrent_uni_streams(8u32.into())
        .stream_receive_window(16384u32.into())
        .receive_window(65536u32.into())
        .send_window(65536)
        .max_idle_timeout(Some(Duration::from_secs(5).try_into().unwrap()))
        .datagram_receive_buffer_size(None)
        .datagram_send_buffer_size(0);
    Arc::new(cfg)
}
pub fn server_config_der(
    cert: Vec<u8>,
    key: Vec<u8>,
    alpn: Option<&[u8]>,
) -> Result<quinn::ServerConfig> {
    if cert.is_empty() || cert.len() > 16384 || key.is_empty() || key.len() > 16384 {
        return Err("invalid TLS DER".into());
    }
    let mut tls = rustls::ServerConfig::builder_with_provider(Arc::new(
        rustls::crypto::ring::default_provider(),
    ))
    .with_protocol_versions(&[&rustls::version::TLS13])?
    .with_no_client_auth()
    .with_single_cert(
        vec![CertificateDer::from(cert)],
        PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(key)),
    )?;
    tls.alpn_protocols = alpn.into_iter().map(|x| x.to_vec()).collect();
    tls.max_early_data_size = 0;
    let mut c = quinn::ServerConfig::with_crypto(Arc::new(QuicServerConfig::try_from(tls)?));
    c.transport_config(transport());
    Ok(c)
}
pub fn server_config(cert: &str, key: &str, alpn: Option<&[u8]>) -> Result<quinn::ServerConfig> {
    server_config_der(file(cert)?, file(key)?, alpn)
}
pub fn client_config_der(ca: Vec<u8>) -> Result<quinn::ClientConfig> {
    if ca.is_empty() || ca.len() > 16384 {
        return Err("invalid TLS CA".into());
    }
    let mut roots = rustls::RootCertStore::empty();
    roots.add(CertificateDer::from(ca))?;
    let mut tls = rustls::ClientConfig::builder_with_provider(Arc::new(
        rustls::crypto::ring::default_provider(),
    ))
    .with_protocol_versions(&[&rustls::version::TLS13])?
    .with_root_certificates(roots)
    .with_no_client_auth();
    tls.alpn_protocols = vec![b"h3".to_vec()];
    tls.enable_early_data = false;
    let mut c = quinn::ClientConfig::new(Arc::new(QuicClientConfig::try_from(tls)?));
    c.transport_config(transport());
    Ok(c)
}
pub fn client_config(ca: &str) -> Result<quinn::ClientConfig> {
    client_config_der(file(ca)?)
}
pub fn check_alpn(c: &quinn::Connection) -> Result<()> {
    let h = c
        .handshake_data()
        .ok_or("missing handshake data")?
        .downcast::<HandshakeData>()
        .map_err(|_| "wrong handshake type")?;
    if h.protocol.as_deref() != Some(b"h3") {
        return Err("exact h3 ALPN required".into());
    }
    Ok(())
}
pub fn loopback_address(value: &str, listen: bool) -> Result<SocketAddr> {
    let addr: SocketAddr = value.parse()?;
    if !addr.ip().is_loopback() || !addr.is_ipv4() || (!listen && addr.port() == 0) {
        return Err("numeric IPv4 loopback only".into());
    }
    Ok(addr)
}
pub fn exact_address(value: &str) -> Result<SocketAddr> {
    loopback_address(value, false)
}
