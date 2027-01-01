//! Private local-only HTTP/1.1 provider prototype. No language builtin, stock
//! runtime ABI, external destination, ambient proxy/trust or provider asset.
use super::{HttpError, HttpRequest, HttpResponse, Proto};
use reqwest::{blocking::{Client, Request}, dns::{Addrs, Name, Resolve, Resolving}, header::{HeaderName, HeaderValue}, Method, Url};
use serde_json::{Map, Value};
use std::{
    io::Read,
    net::{IpAddr, Ipv4Addr, SocketAddr, SocketAddrV4},
    sync::Arc,
    sync::atomic::{AtomicU64, Ordering},
    time::Duration,
};

const BODY_MAX: usize = 4 * 1024 * 1024;
const REQUEST_MAX: usize = 1024 * 1024;
const HEADER_MAX: usize = 64 * 1024;
const HEADER_COUNT: usize = 64;
const ERROR_MAX: usize = 1024;
const RESULT_MAX: usize = 6 * (BODY_MAX + HEADER_MAX) + 8192;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StartError { Busy, Exhausted, Invalid, Unsupported, Internal }

/// Route authority is an explicit local numeric endpoint; no name is ever
/// resolved outside this endpoint. HTTPS has exactly one supplied DER root.
pub enum LocalRoute<'a> {
    Plain { endpoint: SocketAddrV4 },
    Tls { endpoint: SocketAddrV4, trusted_name: &'a str, ca_der: &'a [u8] },
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResultId { domain: u64, generation: u64 }
struct Stored { id: ResultId, bytes: Vec<u8> }

/// Single-owner synchronous prototype. The root identity and generation are
/// private and never reused; there is exactly one live result per owner.
pub struct ResultDomain {
    domain: u64,
    next: u64,
    result: Option<Stored>,
}
impl ResultDomain {
    pub fn new() -> Result<Self, StartError> {
        static NEXT_DOMAIN: AtomicU64 = AtomicU64::new(1);
        let domain = NEXT_DOMAIN.fetch_update(Ordering::Relaxed, Ordering::Relaxed,
            |n| n.checked_add(1)).map_err(|_| StartError::Exhausted)?;
        Ok(Self { domain, next: 1, result: None })
    }
    fn available(&self) -> Result<(), StartError> {
        if self.result.is_some() { return Err(StartError::Busy); }
        if self.next == u64::MAX { return Err(StartError::Exhausted); }
        Ok(())
    }
    /// All admission and request builder checks precede the one dispatch.
    /// A transport failure still owns a terminal result, never a replay.
    pub fn start_local(&mut self, request: &HttpRequest, route: LocalRoute<'_>) -> Result<ResultId, StartError> {
        self.available()?;
        let prepared = prepare(request, route)?;
        self.start_once(request.max_response_bytes, || exchange(prepared, request.max_response_bytes))
    }
    fn start_once(&mut self, limit: usize, dispatch: impl FnOnce() -> Result<HttpResponse, HttpError>) -> Result<ResultId, StartError> {
        self.available()?;
        if limit == 0 || limit > BODY_MAX { return Err(StartError::Invalid); }
        let id = ResultId { domain: self.domain, generation: self.next };
        self.next += 1;
        // Exactly one application dispatch invocation. No size-probe call.
        let result = dispatch();
        let bytes = bounded_projection(result, limit);
        self.result = Some(Stored { id, bytes });
        Ok(id)
    }
    fn owned(&self, id: ResultId) -> Option<&Stored> {
        self.result.as_ref().filter(|row| row.id == id)
    }
    /// Read-only size lookup; never sends anything.
    pub fn size(&self, id: ResultId) -> Option<usize> {
        self.owned(id).map(|row| row.bytes.len())
    }
    /// All offset/length checks before copying. Refused output untouched.
    pub fn copy(&self, id: ResultId, offset: usize, out: &mut [u8]) -> bool {
        let Some(row) = self.owned(id) else { return false; };
        let Some(end) = offset.checked_add(out.len()) else { return false; };
        let Some(source) = row.bytes.get(offset..end) else { return false; };
        out.copy_from_slice(source);
        true
    }
    /// Exact own result retirement. Stale/foreign IDs cannot retire a result.
    pub fn retire(&mut self, id: ResultId) -> bool {
        if self.owned(id).is_none() { return false; }
        self.result = None;
        true
    }
}

// Reqwest's override resolver otherwise delegates unknown names to ambient DNS.
// This resolver has no fallback and returns at most one exact loopback address.
struct OnlyLocalResolver { name: Option<String>, endpoint: SocketAddrV4 }
impl Resolve for OnlyLocalResolver {
    fn resolve(&self, name: Name) -> Resolving {
        let result = if self.name.as_deref() == Some(name.as_str()) {
            let addrs: Addrs = Box::new(std::iter::once(SocketAddr::V4(self.endpoint)));
            Ok(addrs)
        } else {
            Err(std::io::Error::new(std::io::ErrorKind::PermissionDenied, "unadmitted local DNS name").into())
        };
        Box::pin(std::future::ready(result))
    }
}
// Private H1-only explicit trust profile. The prior signed TLS crate remains
// byte-identical to its existing asset source manifests; this uses the same
// locked rustls/ring configuration and exact approved record policy.
fn explicit_http1_config(ca_der: &[u8]) -> Result<rustls::ClientConfig, StartError> {
    if ca_der.is_empty() || ca_der.len() > 16384 { return Err(StartError::Invalid); }
    let mut roots = rustls::RootCertStore::empty();
    roots.add(rustls::pki_types::CertificateDer::from(ca_der.to_vec()))
        .map_err(|_| StartError::Invalid)?;
    let builder = rustls::ClientConfig::builder_with_provider(Arc::new(rustls::crypto::ring::default_provider()))
        .with_protocol_versions(&[&rustls::version::TLS13])
        .map_err(|_| StartError::Internal)?;
    let mut config = builder.with_root_certificates(roots).with_no_client_auth();
    config.alpn_protocols = vec![b"http/1.1".to_vec()];
    config.enable_early_data = false;
    Ok(config)
}
struct Prepared { client: Client, request: Request }
fn prepare(req: &HttpRequest, route: LocalRoute<'_>) -> Result<Prepared, StartError> {
    if req.proto != Proto::Http11 || req.ca_pem.is_some() { return Err(StartError::Unsupported); }
    if req.url.len() > 2048 || req.method.len() > 32 || req.timeout < Duration::from_millis(1) ||
        req.timeout > Duration::from_secs(60) || req.timeout.subsec_nanos() % 1_000_000 != 0 ||
        req.max_response_bytes == 0 || req.max_response_bytes > BODY_MAX ||
        req.body.as_ref().is_some_and(|body| body.len() > REQUEST_MAX) ||
        req.headers.len() > HEADER_COUNT { return Err(StartError::Invalid); }
    let url = Url::parse(&req.url).map_err(|_| StartError::Invalid)?;
    if !url.username().is_empty() || url.password().is_some() || url.fragment().is_some() {
        return Err(StartError::Invalid);
    }
    let endpoint = match &route { LocalRoute::Plain { endpoint } | LocalRoute::Tls { endpoint, .. } => *endpoint };
    if *endpoint.ip() != Ipv4Addr::LOCALHOST || endpoint.port() == 0 ||
        url.port_or_known_default() != Some(endpoint.port()) { return Err(StartError::Invalid); }
    let mut builder = Client::builder().http1_only().no_proxy()
        .dns_resolver(Arc::new(OnlyLocalResolver { name: None, endpoint }))
        .redirect(reqwest::redirect::Policy::none())
        .retry(reqwest::retry::never()).timeout(req.timeout);
    match route {
        LocalRoute::Plain { .. } => {
            if url.scheme() != "http" || url.host_str() != Some("127.0.0.1") { return Err(StartError::Invalid); }
            // Build the unused TLS branch with no roots, not ambient platform trust.
            let config = rustls::ClientConfig::builder_with_provider(Arc::new(rustls::crypto::ring::default_provider()))
                .with_protocol_versions(&[&rustls::version::TLS13]).map_err(|_| StartError::Internal)?
                .with_root_certificates(rustls::RootCertStore::empty()).with_no_client_auth();
            builder = builder.tls_backend_preconfigured(config);
        }
        LocalRoute::Tls { trusted_name, ca_der, .. } => {
            if url.scheme() != "https" || url.host_str() != Some(trusted_name) ||
                trusted_name.is_empty() || trusted_name.len() > 253 ||
                !trusted_name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-') ||
                ca_der.is_empty() || ca_der.len() > 16384 { return Err(StartError::Invalid); }
            // Literal IP URLs bypass DNS overrides; only the exact local IP is admitted.
            if let Ok(ip) = trusted_name.parse::<IpAddr>() {
                if ip != IpAddr::V4(*endpoint.ip()) { return Err(StartError::Invalid); }
            }
            // Exact same H1 DER/ring/TLS1.3 policy, without changing the
            // immutable signed provider's source closure or using its assets.
            let config = explicit_http1_config(ca_der).map_err(|_| StartError::Invalid)?;
            builder = builder.https_only(true)
                .dns_resolver(Arc::new(OnlyLocalResolver { name: Some(trusted_name.to_owned()), endpoint }))
                .tls_backend_preconfigured(config);
        }
    }
    let method = req.method.parse::<Method>().map_err(|_| StartError::Invalid)?;
    let mut headers = reqwest::header::HeaderMap::new();
    let mut total = 0usize;
    for (name, value) in &req.headers {
        total = total.checked_add(name.len()).and_then(|n| n.checked_add(value.len())).ok_or(StartError::Invalid)?;
        if total > HEADER_MAX { return Err(StartError::Invalid); }
        let key = HeaderName::from_bytes(name.as_bytes()).map_err(|_| StartError::Invalid)?;
        if matches!(key.as_str(), "host" | "content-length" | "transfer-encoding" | "connection" |
            "proxy-authorization" | "proxy-connection" | "upgrade" | "expect") ||
            headers.contains_key(&key) { return Err(StartError::Unsupported); }
        let val = HeaderValue::from_str(value).map_err(|_| StartError::Invalid)?;
        headers.insert(key, val);
    }
    let client = builder.build().map_err(|_| StartError::Internal)?;
    let mut rb = client.request(method, url).headers(headers).timeout(req.timeout);
    if let Some(body) = &req.body { rb = rb.body(body.clone()); }
    let request = rb.build().map_err(|_| StartError::Invalid)?;
    Ok(Prepared { client, request })
}

fn exchange(prepared: Prepared, limit: usize) -> Result<HttpResponse, HttpError> {
    // Exactly one execute call. No redirects, retries, proxy or TLS fallback.
    let response = prepared.client.execute(prepared.request)
        .map_err(|_| HttpError("local HTTP transport failed".into()))?;
    if response.version() != reqwest::Version::HTTP_11 {
        return Err(HttpError("unsupported HTTP response version".into()));
    }
    if response.status().is_redirection() {
        return Err(HttpError("unsupported redirect response".into()));
    }
    let status = response.status().as_u16();
    let mut total = 0usize;
    let mut headers = Vec::new();
    for (name, value) in response.headers().iter() {
        // Admission is on raw HTTP header bytes, not the lossy JSON projection.
        total = total.checked_add(name.as_str().len()).and_then(|n| n.checked_add(value.as_bytes().len()))
            .ok_or_else(|| HttpError("response header limit".into()))?;
        if total > HEADER_MAX || headers.len() >= HEADER_COUNT {
            return Err(HttpError("response header limit".into()));
        }
        headers.push((name.as_str().to_string(), value.to_str().unwrap_or("").to_string()));
    }
    let mut body = Vec::new();
    response.take(limit as u64 + 1).read_to_end(&mut body)
        .map_err(|_| HttpError("local HTTP response failed".into()))?;
    if body.len() > limit { return Err(HttpError("response exceeds maxResponseBytes".into())); }
    Ok(HttpResponse { status, version: "HTTP/1.1", headers, body })
}

// Same successful/failure JSON projection as the existing VM/WBC builtin.
// This prototype preserves canonical keys/types, not full transport parity.
fn projection(result: Result<HttpResponse, HttpError>) -> Value {
    let mut object = Map::new();
    match result {
        Ok(response) => {
            let mut headers = Map::new();
            for (k, v) in response.headers { headers.insert(k.to_ascii_lowercase(), Value::String(v)); }
            let body = String::from_utf8_lossy(&response.body).into_owned();
            object.insert("Ok".to_string(), Value::Bool(true));
            object.insert("Status".to_string(), Value::from(response.status));
            object.insert("Version".to_string(), Value::String(response.version.to_string()));
            object.insert("Headers".to_string(), Value::Object(headers));
            object.insert("Body".to_string(), Value::String(body));
            object.insert("Error".to_string(), Value::String(String::new()));
        }
        Err(e) => {
            object.insert("Ok".to_string(), Value::Bool(false));
            object.insert("Status".to_string(), Value::from(0u16));
            object.insert("Version".to_string(), Value::Null);
            object.insert("Headers".to_string(), Value::Object(Map::new()));
            object.insert("Body".to_string(), Value::String(String::new()));
            object.insert("Error".to_string(), Value::String(e.to_string()));
        }
    }
    Value::Object(object)
}
fn bounded_projection(mut result: Result<HttpResponse, HttpError>, limit: usize) -> Vec<u8> {
    if let Ok(response) = &result {
        let header_bytes = response.headers.iter().try_fold(0usize, |n,(k,v)| n.checked_add(k.len())?.checked_add(v.len()));
        if response.body.len() > limit || response.headers.len() > HEADER_COUNT ||
            !header_bytes.is_some_and(|n| n <= HEADER_MAX) {
            result = Err(HttpError("response exceeds prototype limits".into()));
        }
    }
    if result.as_ref().err().is_some_and(|error| error.0.len() > ERROR_MAX) {
        result = Err(HttpError("local HTTP failure".into()));
    }
    // JSON escapes at most six bytes per source byte; lossy UTF-8 replacement
    // at most three. Header/body/error caps plus fixed keys fit RESULT_MAX.
    let bytes = serde_json::to_vec(&projection(result));
    match bytes {
        Ok(bytes) if bytes.len() <= RESULT_MAX => bytes,
        _ => br#"{"Body":"","Error":"response projection failed","Headers":{},"Ok":false,"Status":0,"Version":null}"#.to_vec(),
    }
}
