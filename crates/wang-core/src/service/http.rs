use super::*;
use std::{
    io::{Seek, SeekFrom},
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc,
    },
};
use tiny_http::{Header, Request, Response, Server, StatusCode};
static LISTENER: Mutex<Option<Arc<Server>>> = Mutex::new(None);
static REQUESTS: LazyLock<Mutex<HashMap<u64, Request>>> = LazyLock::new(Default::default);
static IDS: AtomicU64 = AtomicU64::new(1);
const MAX_REQUESTS: usize = 1024;
pub(super) const MAX_JSON: u64 = 16 * 1024 * 1024;
pub(super) const MAX_FORM: u64 = 1024 * 1024 * 1024;
const MAX_GZIP_FILE: u64 = 8 * 1024 * 1024;

fn valid_header(name: &str, value: &str) -> bool {
    !name.is_empty()
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&b))
        && value.bytes().all(|b| b == b'\t' || (32..=126).contains(&b))
}

pub(super) fn request_headers(headers: &[Header]) -> Result<V> {
    let mut out = json!({});
    let mut bytes = 0;
    for header in headers {
        let key = header.field.as_str().as_str().to_ascii_lowercase();
        let value = header.value.as_str();
        bytes += key.len() + value.len() + 4;
        if bytes > 65536 || !valid_header(&key, value) {
            return Err("invalid request headers".into());
        }
        if key == "content-length"
            && (value.is_empty()
                || !value.bytes().all(|b| b.is_ascii_digit())
                || value.parse::<usize>().is_err())
        {
            return Err("invalid length".into());
        }
        if key == "transfer-encoding" && !value.eq_ignore_ascii_case("chunked") {
            return Err("invalid encoding".into());
        }
        if let Some(prev) = out[&key].as_str() {
            if matches!(
                key.as_str(),
                "host"
                    | "origin"
                    | "authorization"
                    | "x-api-key"
                    | "cookie"
                    | "content-length"
                    | "content-type"
                    | "transfer-encoding"
                    | "range"
                    | "if-range"
            ) {
                return Err("duplicate singleton".into());
            }
            out[key] = json!(format!("{prev}, {value}"));
        } else {
            out[key] = json!(value)
        }
    }
    if !out["transfer-encoding"].is_null() && !out["content-length"].is_null() {
        return Err("ambiguous length".into());
    }
    Ok(out)
}

fn validate_response(d: &V) -> Result<u16> {
    let status = num(&d["status"]);
    if !(200..=599).contains(&status) {
        return Err("invalid status".into());
    }
    let mut seen = std::collections::HashSet::new();
    for (name, value) in d["headers"].as_object().ok_or("headers")? {
        let key = name.to_ascii_lowercase();
        if !valid_header(name, value.as_str().ok_or("invalid response value")?)
            || matches!(key.as_str(), "content-length" | "transfer-encoding")
            || !seen.insert(key)
        {
            return Err("invalid response header".into());
        }
    }
    Ok(status as u16)
}

#[derive(Default)]
struct Staged(Vec<PathBuf>);
impl Staged {
    fn create(&mut self, path: &Path) -> std::io::Result<fs::File> {
        let file = fs::File::create_new(path)?;
        self.0.push(path.to_owned());
        Ok(file)
    }
}
impl Drop for Staged {
    fn drop(&mut self) {
        for path in self.0.drain(..) {
            let _ = fs::remove_file(path);
        }
    }
}

struct Http1Reader<'a>(&'a mut Request);

impl Read for Http1Reader<'_> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        self.0.as_reader().read(buf)
    }
}

pub(super) fn receive_form(req: impl Read + Send, length: u64, d: &V) -> Result<V> {
    let stream = futures_util::stream::try_unfold(req, |mut r| async move {
        let mut bytes = vec![0; 65536];
        let n = r.read(&mut bytes)?;
        bytes.truncate(n);
        Ok::<_, std::io::Error>(if n == 0 {
            None
        } else {
            Some((bytes::Bytes::from(bytes), r))
        })
    });
    futures_executor::block_on(parse_form(stream, length, d, false))
}

pub(super) async fn receive_form_stream(
    stream: impl futures_util::Stream<Item = std::io::Result<bytes::Bytes>> + Send,
    length: u64,
    d: &V,
) -> Result<V> {
    parse_form(stream, length, d, true).await
}

// Only a single chunk of a file is owned by the writer. During cancellation
// the staging guard follows the active file write, including while queued.
async fn parse_form(
    stream: impl futures_util::Stream<Item = std::io::Result<bytes::Bytes>> + Send,
    length: u64,
    d: &V,
    asynchronous: bool,
) -> Result<V> {
    use futures_util::StreamExt;
    let max_files = num(&d["maxFiles"]);
    let max_size = num(&d["maxBytes"]);
    if length > MAX_FORM || !(1..=1024).contains(&max_files) || !(1..=MAX_FORM).contains(&max_size)
    {
        return Err("multipart limits".into());
    }
    let boundary = multer::parse_boundary(s(&d["type"]))?;
    let dir = Path::new(s(&d["dir"]));
    if dir.as_os_str().is_empty() || !fs::symlink_metadata(dir)?.is_dir() {
        return Err("invalid staging directory".into());
    }
    let mut staged = Staged::default();
    let mut files = vec![];
    let mut fields = json!({});
    let mut remaining = length;
    {
        let checked = stream.map(|result| {
            let bytes = result?;
            remaining = remaining
                .checked_sub(bytes.len() as u64)
                .ok_or(std::io::ErrorKind::InvalidData)?;
            Ok::<_, std::io::Error>(bytes)
        });
        futures_util::pin_mut!(checked);
        let mut parser = multer::Multipart::new(checked.as_mut(), boundary);
        while let Some(mut f) = parser.next_field().await? {
            let key = f.name().unwrap_or("").to_string();
            if let Some(name) = f.file_name().map(str::to_owned) {
                if files.len() >= max_files as usize {
                    return Err("too many".into());
                }
                let p = dir.join(files.len().to_string());
                let mut output = if asynchronous {
                    let dest = p.clone();
                    let (guard, file) = tokio::task::spawn_blocking(move || {
                        let file = staged.create(&dest)?;
                        Ok::<_, std::io::Error>((staged, file))
                    })
                    .await??;
                    staged = guard;
                    file
                } else {
                    staged.create(&p)?
                };
                let mut size = 0u64;
                while let Some(chunk) = f.chunk().await? {
                    size += chunk.len() as u64;
                    if size > max_size {
                        return Err("too large".into());
                    }
                    if asynchronous {
                        (staged, output) = tokio::task::spawn_blocking(move || {
                            output.write_all(&chunk)?;
                            Ok::<_, std::io::Error>((staged, output))
                        })
                        .await??;
                    } else {
                        output.write_all(&chunk)?;
                    }
                }
                files.push(json!({"name":name,"field":key,"path":p.to_string_lossy().replace('\\',"/"),"bytes":size}));
            } else {
                if !fields[&key].is_null() || fields.as_object().unwrap().len() >= 16 {
                    return Err("duplicate".into());
                }
                let mut bytes = vec![];
                while let Some(chunk) = f.chunk().await? {
                    if bytes.len() + chunk.len() > 65536 {
                        return Err("field".into());
                    }
                    bytes.extend_from_slice(&chunk);
                }
                fields[key] = json!(String::from_utf8(bytes)?);
            }
        }
        drop(parser);
        // The closing delimiter may be delivered before transport EOF.
        while let Some(extra) = checked.next().await {
            extra?;
        }
    }
    if remaining != 0 {
        return Err("truncated form".into());
    }
    staged.0.clear();
    Ok(json!({"files":files,"fields":fields}))
}

pub(super) enum ResponseBody {
    File(fs::File, u64),
    Bytes(Vec<u8>),
}

pub(super) struct PreparedReply {
    pub status: u16,
    pub headers: Vec<Header>,
    pub body: ResponseBody,
}

pub(super) fn prepare_reply(d: &V, accept_encoding: Option<&str>) -> Result<PreparedReply> {
    let mut status = validate_response(d)?;
    let mut headers = vec![];
    let mut header = |key: &str, val: &str| {
        if let Ok(h) = Header::from_bytes(key.as_bytes(), val.as_bytes()) {
            headers.push(h)
        }
    };
    for (key, val) in d["headers"].as_object().ok_or("headers")? {
        header(key, s(val))
    }
    let path = s(&d["file"]);
    let mut body = if path.is_empty() {
        s(&d["text"]).as_bytes().to_vec()
    } else {
        vec![]
    };
    let varies = d["headers"]
        .as_object()
        .ok_or("headers")?
        .iter()
        .any(|(name, val)| {
            name.eq_ignore_ascii_case("Vary")
                && s(val).split(',').any(|token| {
                    let field = token.trim();
                    field == "*" || field.eq_ignore_ascii_case("Accept-Encoding")
                })
        });
    if (d["gzip"] == true || d["compress"] == true) && !varies {
        header("Vary", "Accept-Encoding");
    }
    let coding = super::encoding::select(d, accept_encoding);
    let gzip = coding.is_some()
        && status == 200
        && s(&d["range"]).is_empty()
        && (path.is_empty()
            || (fs::metadata(path)?.len() <= MAX_GZIP_FILE
                && d["headers"]
                    .as_object()
                    .ok_or("headers")?
                    .iter()
                    .any(|(name, val)| {
                        name.eq_ignore_ascii_case("Content-Type") && {
                            let t = s(val).to_ascii_lowercase();
                            t.starts_with("text/")
                                || t.starts_with("application/json")
                                || t.starts_with("image/svg+xml")
                        }
                    })));
    if !path.is_empty() && status != 304 && !gzip {
        let mut f = fs::File::open(path)?;
        let size = f.metadata()?.len();
        let mut start = 0;
        let mut end = size.saturating_sub(1);
        let range = s(&d["range"]);
        if status == 200 && !range.is_empty() {
            let selection = range
                .strip_prefix("bytes=")
                .and_then(|p| p.split_once('-'))
                .and_then(|(a, b)| {
                    if a.is_empty() {
                        Some((size.saturating_sub(b.parse().ok()?), end))
                    } else {
                        Some((
                            a.parse().ok()?,
                            if b.is_empty() {
                                end
                            } else {
                                end.min(b.parse().ok()?)
                            },
                        ))
                    }
                });
            match selection {
                Some((a, b)) if a <= b && a < size => {
                    start = a;
                    end = b;
                    status = 206;
                    header("Content-Range", &format!("bytes {start}-{end}/{size}"));
                }
                _ => {
                    header("Content-Range", &format!("bytes */{size}"));
                    return Ok(PreparedReply {
                        status: 416,
                        headers,
                        body: ResponseBody::Bytes(Vec::new()),
                    });
                }
            }
        }
        f.seek(SeekFrom::Start(start))?;
        let n = (end + 1 - start).min(size);
        return Ok(PreparedReply {
            status,
            headers,
            body: ResponseBody::File(f, n),
        });
    } else {
        if status == 304 {
            body.clear()
        } else if !path.is_empty() {
            fs::File::open(path)?
                .take(MAX_GZIP_FILE + 1)
                .read_to_end(&mut body)?;
            if body.len() as u64 > MAX_GZIP_FILE {
                return Err("file changed".into());
            }
        }
        if gzip && body.len() > 512 {
            let (name, bytes) = super::encoding::encode(coding.unwrap(), &body)?;
            body = bytes;
            header("Content-Encoding", name)
        }
        Ok(PreparedReply {
            status,
            headers,
            body: ResponseBody::Bytes(body),
        })
    }
}

fn reply(req: Request, d: &V) -> Result<()> {
    let accept_encoding = req
        .headers()
        .iter()
        .find(|h| h.field.equiv("Accept-Encoding"))
        .map(|h| h.value.as_str());
    let PreparedReply {
        status,
        headers,
        body,
    } = prepare_reply(d, accept_encoding)?;
    let (reader, n): (Box<dyn Read + Send>, usize) = match body {
        ResponseBody::File(file, len) => (Box::new(file.take(len)), usize::try_from(len)?),
        ResponseBody::Bytes(bytes) => {
            let len = bytes.len();
            (Box::new(std::io::Cursor::new(bytes)), len)
        }
    };
    req.respond(
        Response::new(StatusCode(status), headers, reader, Some(n), None)
            .with_chunked_threshold(usize::MAX),
    )?;
    Ok(())
}
pub fn io(op: &str, d: &V) -> Result<V> {
    if op == "listen" {
        let server = Server::http(s(d)).map_err(|_| "bind")?;
        let port = server.server_addr().to_ip().ok_or("ip")?.port();
        *LISTENER.lock().unwrap() = Some(Arc::new(server));
        return Ok(json!(port));
    }
    if op == "accept" {
        let server = LISTENER.lock().unwrap().clone();
        let Some(server) = server else {
            if super::tcp_http::is_listening() {
                return super::tcp_http::io("tcp_accept", d);
            }
            return super::h3::io("h3_accept", d);
        };
        let Some(req) = server.recv_timeout(Duration::from_millis(num(d)))? else {
            return Ok(V::Null);
        };
        let id = IDS.fetch_add(1, Ordering::Relaxed);
        let Ok(h) = request_headers(req.headers()) else {
            req.respond(Response::empty(400))?;
            return Ok(V::Null);
        };
        if req.url().len() > 16384 {
            req.respond(Response::empty(414))?;
            return Ok(V::Null);
        }
        let (path, query) = req.url().split_once('?').unwrap_or((req.url(), ""));
        let q: HashMap<_, _> = url::form_urlencoded::parse(query.as_bytes())
            .into_owned()
            .collect();
        let v = json!({"rid":id,"peer":req.remote_addr().map(|a|a.ip().to_string()),"method":req.method().as_str(),"headers":h,"path":path,"query":q,"length":req.body_length()});
        let mut pending = REQUESTS.lock().unwrap();
        if pending.len() >= MAX_REQUESTS {
            drop(pending);
            req.respond(Response::empty(503))?;
            return Ok(V::Null);
        }
        pending.insert(id, req);
        return Ok(v);
    }
    let id = num(&d["rid"]);
    if super::h3::is_request(id) {
        return super::h3::io(op, d);
    }
    let mut req = REQUESTS.lock().unwrap().remove(&id).ok_or("request")?;
    if op == "reply" {
        reply(req, d)?;
        return Ok(json!(true));
    }
    let value = if op == "body" {
        let mut bytes = vec![];
        let n = num(&d["limit"]).min(MAX_JSON);
        match req.as_reader().take(n + 1).read_to_end(&mut bytes) {
            Ok(0) => json!({}),
            Ok(len) if len as u64 <= n => serde_json::from_slice(&bytes).unwrap_or(V::Null),
            _ => V::Null,
        }
    } else {
        match req.body_length() {
            Some(length) => {
                receive_form(Http1Reader(&mut req), length as u64, d).unwrap_or(V::Null)
            }
            None => V::Null,
        }
    };
    REQUESTS.lock().unwrap().insert(id, req);
    Ok(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn header(name: &str, value: &str) -> Header {
        Header::from_bytes(name.as_bytes(), value.as_bytes()).unwrap()
    }

    #[test]
    fn singletons_and_message_length_are_unambiguous() {
        for key in [
            "Host",
            "Origin",
            "Authorization",
            "X-API-Key",
            "Cookie",
            "Content-Length",
            "Range",
        ] {
            assert!(
                request_headers(&[header(key, "1"), header(&key.to_ascii_lowercase(), "2")])
                    .is_err()
            );
        }
        assert!(request_headers(&[
            header("Transfer-Encoding", "chunked"),
            header("Content-Length", "12")
        ])
        .is_err());
        assert!(request_headers(&[header("Content-Length", "-1")]).is_err());
        let ok = request_headers(&[
            header("Host", "localhost"),
            header("Accept", "a"),
            header("accept", "b"),
        ])
        .unwrap();
        assert_eq!(ok["host"], "localhost");
        assert_eq!(ok["accept"], "a, b");
    }

    #[test]
    fn controls_and_invalid_status_are_rejected_before_output() {
        assert!(validate_response(&json!({"status":200,"headers":{"X-Test":"safe"}})).is_ok());
        for item in [
            json!({"status":100,"headers":{}}),
            json!({"status":65736,"headers":{}}),
            json!({"status":200,"headers":{"X-Header":"line\nvalue"}}),
            json!({"status":200,"headers":{"Content-Length":"13"}}),
            json!({"status":200,"headers":{"Bad Header":"value"}}),
            json!({"status":200,"headers":{"X":"a","x":"b"}}),
        ] {
            assert!(validate_response(&item).is_err());
        }
    }

    #[test]
    fn partial_form_cleanup_keeps_foreign_files() {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("target")
            .join(format!("form-{}", hex::encode(random(12))));
        fs::create_dir_all(&dir).unwrap();
        let user = dir.join("existing");
        let ours = dir.join("0");
        fs::write(&user, b"keep").unwrap();
        {
            let mut stage = Staged::default();
            stage.create(&ours).unwrap();
            assert!(stage.create(&user).is_err());
        }
        assert!(!ours.exists());
        assert_eq!(fs::read(&user).unwrap(), b"keep");
        fs::remove_file(user).unwrap();
        fs::remove_dir(dir).unwrap();
    }
}
