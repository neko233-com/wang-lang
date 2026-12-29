// Application metadata codec, not wire HTTP3/QPACK. Exact H2-compatible
// bounded u16 count/name/value TLV; secure HTTPS pseudo-header policy.
use http::{HeaderMap, HeaderName, HeaderValue, Method, Request, Response, StatusCode, Uri};
pub const MAX: usize = 16384;
const FIELDS: usize = 128;
type Field = (Vec<u8>, Vec<u8>);
fn valid(n: &[u8], v: &[u8]) -> bool {
    !n.is_empty()
        && n.len() <= 128
        && v.len() <= 8192
        && !n
            .iter()
            .any(|x| x.is_ascii_uppercase() || *x <= 32 || *x >= 127)
        && !v.iter().any(|x| (*x < 32 && *x != 9) || *x == 127)
}
fn decode(raw: &[u8]) -> Option<Vec<Field>> {
    if raw.len() < 2 || raw.len() > MAX {
        return None;
    }
    let num = u16::from_be_bytes(raw[..2].try_into().ok()?) as usize;
    if num > FIELDS {
        return None;
    }
    let mut p = 2;
    let mut list = Vec::with_capacity(num);
    let mut budget = 0usize;
    for _ in 0..num {
        let h = raw.get(p..p + 4)?;
        let n = u16::from_be_bytes(h[..2].try_into().ok()?) as usize;
        let v = u16::from_be_bytes(h[2..].try_into().ok()?) as usize;
        p += 4;
        let name = raw.get(p..p + n)?;
        p += n;
        let value = raw.get(p..p + v)?;
        p += v;
        budget = budget.checked_add(n + v + 32)?;
        if budget > MAX || !valid(name, value) {
            return None;
        }
        list.push((name.to_vec(), value.to_vec()));
    }
    if p != raw.len() {
        return None;
    }
    Some(list)
}
fn encode(fields: Vec<Field>) -> Option<Vec<u8>> {
    if fields.len() > FIELDS {
        return None;
    }
    let mut result = (fields.len() as u16).to_be_bytes().to_vec();
    let mut budget = 0;
    for (n, v) in fields {
        if !valid(&n, &v) {
            return None;
        }
        budget += n.len() + v.len() + 32;
        if budget > MAX || result.len() + 4 + n.len() + v.len() > MAX {
            return None;
        }
        result.extend_from_slice(&(n.len() as u16).to_be_bytes());
        result.extend_from_slice(&(v.len() as u16).to_be_bytes());
        result.extend(n);
        result.extend(v);
    }
    Some(result)
}
fn normal(fields: Vec<Field>) -> Option<HeaderMap> {
    let mut h = HeaderMap::new();
    for (n, v) in fields {
        if matches!(
            n.as_slice(),
            b"connection"
                | b"proxy-connection"
                | b"keep-alive"
                | b"transfer-encoding"
                | b"upgrade"
                | b"host"
        ) {
            return None;
        }
        if n == b"te" && v != b"trailers" {
            return None;
        }
        let name = HeaderName::from_bytes(&n).ok()?;
        let value = HeaderValue::from_bytes(&v).ok()?;
        if n == b"content-length" {
            if h.contains_key(&name)
                || v.is_empty()
                || v.len() > 19
                || !v.iter().all(u8::is_ascii_digit)
                || std::str::from_utf8(&v).ok()?.parse::<i64>().is_err()
            {
                return None;
            }
        }
        h.append(name, value);
    }
    Some(h)
}
fn split(raw: &[u8], allowed: &[&[u8]]) -> Option<(Vec<Option<String>>, HeaderMap)> {
    let mut pseudos = vec![None; allowed.len()];
    let mut ordinary = vec![];
    let mut regular = false;
    for (n, v) in decode(raw)? {
        if n.first() == Some(&b':') {
            if regular {
                return None;
            }
            let index = allowed.iter().position(|x| *x == n.as_slice())?;
            if pseudos[index].is_some() {
                return None;
            }
            pseudos[index] = Some(String::from_utf8(v).ok()?);
        } else {
            regular = true;
            ordinary.push((n, v));
        }
    }
    Some((pseudos, normal(ordinary)?))
}
pub fn request(raw: &[u8]) -> Option<Request<()>> {
    let (p, h) = split(raw, &[b":method", b":scheme", b":authority", b":path"])?;
    let method = Method::from_bytes(p[0].as_ref()?.as_bytes()).ok()?;
    if method == Method::CONNECT || p[1].as_deref() != Some("https") {
        return None;
    }
    let authority = p[2].as_ref()?;
    let path = p[3].as_ref()?;
    if authority.contains('@') || !path.starts_with('/') || path.starts_with("//") {
        return None;
    }
    let uri = Uri::builder()
        .scheme("https")
        .authority(authority.as_str())
        .path_and_query(path.as_str())
        .build()
        .ok()?;
    let mut r = Request::builder()
        .method(method)
        .uri(uri)
        .version(http::Version::HTTP_3)
        .body(())
        .ok()?;
    *r.headers_mut() = h;
    Some(r)
}
pub fn response(raw: &[u8]) -> Option<Response<()>> {
    let (p, h) = split(raw, &[b":status"])?;
    let status = StatusCode::from_bytes(p[0].as_ref()?.as_bytes()).ok()?;
    if !(200..=599).contains(&status.as_u16()) {
        return None;
    }
    let mut r = Response::builder()
        .status(status)
        .version(http::Version::HTTP_3)
        .body(())
        .ok()?;
    *r.headers_mut() = h;
    Some(r)
}
pub fn trailers(raw: &[u8]) -> Option<HeaderMap> {
    let (_, h) = split(raw, &[])?;
    if h.contains_key("content-length") || h.contains_key("te") {
        return None;
    }
    Some(h)
}
fn field(n: &str, v: &str) -> Field {
    (n.as_bytes().to_vec(), v.as_bytes().to_vec())
}
fn with_headers(mut f: Vec<Field>, h: &HeaderMap) -> Option<Vec<u8>> {
    let ordinary: Vec<_> = h
        .iter()
        .map(|(n, v)| (n.as_str().as_bytes().to_vec(), v.as_bytes().to_vec()))
        .collect();
    normal(ordinary.clone())?;
    f.extend(ordinary);
    encode(f)
}
pub fn request_bytes(r: &Request<()>) -> Option<Vec<u8>> {
    if r.method() == Method::CONNECT || r.uri().scheme_str() != Some("https") {
        return None;
    }
    let auth = r.uri().authority()?.as_str();
    let path = r.uri().path_and_query()?.as_str();
    if auth.contains('@') || !path.starts_with('/') || path.starts_with("//") {
        return None;
    }
    with_headers(
        vec![
            field(":method", r.method().as_str()),
            field(":scheme", "https"),
            field(":authority", auth),
            field(":path", path),
        ],
        r.headers(),
    )
}
pub fn response_bytes(r: &Response<()>) -> Option<Vec<u8>> {
    if !(200..=599).contains(&r.status().as_u16()) {
        return None;
    }
    with_headers(vec![field(":status", r.status().as_str())], r.headers())
}
pub fn trailers_bytes(h: &HeaderMap) -> Option<Vec<u8>> {
    if h.contains_key("content-length") || h.contains_key("te") {
        return None;
    }
    with_headers(vec![], h)
}
