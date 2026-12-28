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
const MAX_JSON: u64 = 16 * 1024 * 1024;
const MAX_FORM: u64 = 1024 * 1024 * 1024;
const MAX_GZIP_FILE: u64 = 8 * 1024 * 1024;

fn valid_header(name: &str, value: &str) -> bool {
    !name.is_empty()
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&b))
        && value.bytes().all(|b| b == b'\t' || (32..=126).contains(&b))
}

fn request_headers(headers: &[Header]) -> Result<V> {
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

fn receive_form(req: &mut Request, d: &V) -> Result<V> {
    let max_files = num(&d["maxFiles"]);
    let max_size = num(&d["maxBytes"]);
    let length = req.body_length().ok_or("length required")? as u64;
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
    let stream = futures_util::stream::try_unfold(req, |r| async move {
        let mut bytes = vec![0; 65536];
        let n = r.as_reader().read(&mut bytes)?;
        bytes.truncate(n);
        Ok::<_, std::io::Error>(if n == 0 { None } else { Some((bytes, r)) })
    });
    futures_executor::block_on(async {
        let mut parser = multer::Multipart::new(stream, boundary);
        let mut files = vec![];
        let mut fields = json!({});
        while let Some(mut f) = parser.next_field().await? {
            let key = f.name().unwrap_or("").to_string();
            if let Some(name) = f.file_name().map(str::to_owned) {
                if files.len() >= max_files as usize {
                    return Err("too many".into());
                }
                let p = dir.join(files.len().to_string());
                let mut output = staged.create(&p)?;
                let mut size = 0;
                while let Some(chunk) = f.chunk().await? {
                    size += chunk.len();
                    if size as u64 > max_size {
                        return Err("too large".into());
                    }
                    output.write_all(&chunk)?;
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
        staged.0.clear();
        Ok(json!({"files":files,"fields":fields}))
    })
}
fn reply(req: Request, d: &V) -> Result<()> {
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
    let gzip = d["gzip"] == true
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
                    req.respond(Response::new(
                        StatusCode(416),
                        headers,
                        std::io::empty(),
                        Some(0),
                        None,
                    ))?;
                    return Ok(());
                }
            }
        }
        f.seek(SeekFrom::Start(start))?;
        let n = (end + 1 - start).min(size);
        req.respond(
            Response::new(
                StatusCode(status),
                headers,
                f.take(n),
                Some(n as usize),
                None,
            )
            .with_chunked_threshold(usize::MAX),
        )?;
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
            let mut z = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
            z.write_all(&body)?;
            body = z.finish()?;
            header("Content-Encoding", "gzip")
        }
        let size = body.len();
        req.respond(
            Response::new(
                StatusCode(status),
                headers,
                std::io::Cursor::new(body),
                Some(size),
                None,
            )
            .with_chunked_threshold(usize::MAX),
        )?;
    }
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
        let server = LISTENER.lock().unwrap().clone().ok_or("listen")?;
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
        receive_form(&mut req, d).unwrap_or(V::Null)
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
