//! Response negotiation for both TCP HTTP and HTTP/3.
use super::{s, Result, V};
use std::io::Write;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Coding {
    Brotli,
    Gzip,
}

fn quality(value: &str) -> u16 {
    let (n, fraction) = value.split_once('.').unwrap_or((value, ""));
    if fraction.len() > 3 || !fraction.bytes().all(|b| b.is_ascii_digit()) {
        return 0;
    }
    let q = fraction.parse::<u16>().unwrap_or(0) * 10u16.pow(3 - fraction.len() as u32);
    match n {
        "1" if q == 0 => 1000,
        "0" => q,
        _ => 0,
    }
}

pub(super) fn select(d: &V, accept: Option<&str>) -> Option<Coding> {
    let auto = d["compress"] == true;
    if !auto && d["gzip"] != true {
        return None;
    }
    if !s(&d["range"]).is_empty()
        || d["headers"].as_object()?.iter().any(|(k, v)| {
            k.eq_ignore_ascii_case("content-encoding")
                || k.eq_ignore_ascii_case("content-range")
                || (k.eq_ignore_ascii_case("cache-control")
                    && s(v)
                        .split(',')
                        .any(|v| v.trim().eq_ignore_ascii_case("no-transform")))
        })
    {
        return None;
    }
    let (mut gzip, mut br, mut wildcard, mut identity) = (None, None, None, 0);
    for entry in accept?.split(',') {
        let mut parts = entry.split(';');
        let name = parts.next()?.trim().to_ascii_lowercase();
        let q = match (parts.next(), parts.next()) {
            (None, _) => 1000,
            (Some(raw), None) => raw
                .trim()
                .split_once('=')
                .filter(|(key, _)| key.trim().eq_ignore_ascii_case("q"))
                .map_or(0, |(_, v)| quality(v.trim())),
            _ => 0,
        };
        match name.as_str() {
            "br" => br = Some(q),
            "gzip" | "x-gzip" => gzip = Some(q),
            "*" => wildcard = Some(q),
            "identity" => identity = q,
            _ => {}
        }
    }
    let gzip = gzip.or(wildcard).unwrap_or(0);
    let br = if auto {
        br.or(wildcard).unwrap_or(0)
    } else {
        0
    };
    if br.max(gzip) == 0 || br.max(gzip) < identity {
        None
    } else if br >= gzip {
        Some(Coding::Brotli)
    } else {
        Some(Coding::Gzip)
    }
}

pub(super) fn encode(coding: Coding, body: &[u8]) -> Result<(&'static str, Vec<u8>)> {
    match coding {
        Coding::Gzip => {
            let mut encoder =
                flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
            encoder.write_all(body)?;
            Ok(("gzip", encoder.finish()?))
        }
        Coding::Brotli => {
            let mut encoded = Vec::new();
            {
                let mut writer = brotli::CompressorWriter::new(&mut encoded, 16384, 4, 20);
                writer.write_all(body)?;
            }
            Ok(("br", encoded))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::io::Read;
    #[test]
    fn negotiate_and_decode() {
        let mut d = json!({"compress":true, "headers":{}});
        assert_eq!(select(&d, None), None);
        assert_eq!(select(&d, Some("BR, gzip")), Some(Coding::Brotli));
        assert_eq!(select(&d, Some("br;q=0, *;q=0.6")), Some(Coding::Gzip));
        assert_eq!(select(&d, Some("br;q=0.1, gzip;q=1")), Some(Coding::Gzip));
        assert_eq!(select(&d, Some("br;q=1.01, gzip;q=0")), None);
        assert_eq!(select(&d, Some("br;q=0.4, identity")), None);
        d["range"] = json!("bytes=0-20");
        assert_eq!(select(&d, Some("gzip")), None);
        d["range"] = V::Null;
        d["headers"]["Cache-Control"] = json!("private, no-transform");
        assert_eq!(select(&d, Some("*")), None);
        d["headers"] = json!({"Content-Encoding":"br"});
        assert_eq!(select(&d, Some("gzip")), None);
        let body = "音频中心".repeat(512);
        for coding in [Coding::Brotli, Coding::Gzip] {
            let (label, encoded) = encode(coding, body.as_bytes()).unwrap();
            let mut decoded = String::new();
            assert!(encoded.len() < body.len());
            match label {
                "br" => brotli::Decompressor::new(&encoded[..], 4096).read_to_string(&mut decoded),
                "gzip" => flate2::read::GzDecoder::new(&encoded[..]).read_to_string(&mut decoded),
                _ => unreachable!(),
            }
            .unwrap();
            assert_eq!(body, decoded);
        }
    }
}
