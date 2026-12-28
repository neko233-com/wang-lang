//! Trusted service file codecs. No path from an archive is used as an OS
//! path until it has passed the same checks used by the writer and lister.
use super::{json, random, Result, V};
use flate2::{read::MultiGzDecoder, write::GzEncoder, Compression};
use std::{
    collections::BTreeMap,
    fs::{self, File},
    io::{self, BufReader, Read, Seek, SeekFrom, Write},
    path::{Component, Path, PathBuf},
};

const BLOCK: usize = 64 * 1024;
const METADATA_LIMIT: u64 = 16 * 1024 * 1024;

fn number(q: &V, key: &str, default: u64, upper: u64) -> Result<u64> {
    match q.get(key) {
        Some(value) => value
            .as_u64()
            .filter(|n| (1..=upper).contains(n))
            .ok_or_else(|| key.to_owned().into()),
        None => Ok(default),
    }
}

fn absent(path: &Path) -> Result<()> {
    match fs::symlink_metadata(path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e.into()),
        Ok(_) => Err("destination exists".into()),
    }
}

// The service can address absolute host files. Never dereference a link,
// junction, or device supplied as a source or as a destination ancestor.
pub(super) fn physical(path: &Path, directory: bool) -> Result<()> {
    let mut current = PathBuf::new();
    for part in path.components() {
        if matches!(part, Component::ParentDir) {
            return Err("parent traversal".into());
        }
        current.push(part);
        if !matches!(part, Component::Normal(_)) {
            continue;
        }
        let meta = fs::symlink_metadata(&current)?;
        if meta.is_symlink() {
            return Err("link".into());
        }
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt;
            if meta.file_attributes() & 0x400 != 0 {
                return Err("reparse point".into());
            }
        }
        if if directory || current != path {
            !meta.is_dir()
        } else {
            !meta.is_file()
        } {
            return Err("unexpected file type".into());
        }
    }
    Ok(())
}

fn source(value: &V) -> Result<File> {
    let path = Path::new(value.as_str().ok_or("input")?);
    if path.file_name().is_none() {
        return Err("input file".into());
    }
    physical(path, false)?;
    let file = File::open(path)?;
    if !file.metadata()?.is_file() {
        return Err("regular file required".into());
    }
    Ok(file)
}

// Writes are private until every member and all checksums have succeeded.
struct Stage {
    output: PathBuf,
    dir: PathBuf,
}

impl Stage {
    fn new(value: &V) -> Result<Self> {
        let path = Path::new(value.as_str().ok_or("output")?);
        if path.file_name().is_none() {
            return Err("destination".into());
        }
        let parent = path.parent().ok_or("parent")?;
        physical(parent, true)?;
        absent(path)?;
        let dir = parent.join(format!(".wang-archive-{}", hex::encode(random(16))));
        let mut builder = fs::DirBuilder::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            builder.mode(0o700);
        }
        builder.create(&dir)?;
        Ok(Self {
            output: path.into(),
            dir,
        })
    }

    fn file(&self) -> PathBuf {
        self.dir.join("payload")
    }

    fn publish(&self, directory: bool) -> Result<()> {
        absent(&self.output)?;
        if directory {
            fs::rename(&self.dir, &self.output)?;
        } else {
            // A concurrent creator of the same file wins. Never replace it.
            fs::hard_link(self.file(), &self.output)?;
        }
        Ok(())
    }
}

impl Drop for Stage {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

// Bound the archive bytes, including headers. ZIP updates local headers
// through Seek, so the ceiling applies to offsets, not the write count.
struct Output {
    file: File,
    pos: u64,
    max: u64,
}
impl Write for Output {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if bytes.len() as u64 > self.max.saturating_sub(self.pos) {
            return Err(io::Error::other("archive too large"));
        }
        let n = self.file.write(bytes)?;
        self.pos += n as u64;
        Ok(n)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.file.flush()
    }
}
impl Seek for Output {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        self.pos = self.file.seek(to)?;
        Ok(self.pos)
    }
}

struct Catalog {
    max_bytes: u64,
    max_entries: usize,
    total: u64,
    names: BTreeMap<String, bool>,
    items: Vec<V>,
}
impl Catalog {
    fn new(q: &V) -> Result<Self> {
        Ok(Self {
            max_bytes: number(q, "maxBytes", 512 * 1024 * 1024, i64::MAX as u64)?,
            max_entries: number(q, "maxEntries", 4096, 65535)? as usize,
            total: 0,
            names: BTreeMap::new(),
            items: Vec::new(),
        })
    }
    fn add(&mut self, raw: &str, size: u64, dir: bool) -> Result<String> {
        if self.items.len() >= self.max_entries
            || size > self.max_bytes - self.total
            || (dir && size != 0)
        {
            return Err("member limit".into());
        }
        let name = raw.trim_start_matches("./");
        let name = if dir {
            name.strip_suffix('/').unwrap_or(name)
        } else {
            name
        };
        if name.is_empty()
            || name.len() > 1024
            || name.starts_with('/')
            || name.contains(['\\', ':', '<', '>', '|', '?', '*', '"'])
            || name.chars().any(char::is_control)
        {
            return Err("unsafe member name".into());
        }
        let key = name.to_lowercase();
        let mut start = 0;
        for (index, part) in key.split('/').enumerate() {
            let stem = part.split('.').next().unwrap().trim_end();
            if index >= 64
                || part.is_empty()
                || part.ends_with(['.', ' '])
                || matches!(stem, "con" | "prn" | "aux" | "nul" | "conin$" | "conout$")
                || stem
                    .strip_prefix("com")
                    .or_else(|| stem.strip_prefix("lpt"))
                    .is_some_and(|n| {
                        matches!(
                            n,
                            "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³"
                        )
                    })
            {
                return Err("unsafe member component".into());
            }
            if start != 0 && self.names.get(&key[..start - 1]) == Some(&false) {
                return Err("member below a file".into());
            }
            start += part.len() + 1;
        }
        if !dir {
            let prefix = format!("{key}/");
            if self
                .names
                .range(prefix.clone()..)
                .next()
                .is_some_and(|(k, _)| k.starts_with(&prefix))
            {
                return Err("member replaces directory".into());
            }
        }
        if self.names.insert(key, dir).is_some() {
            return Err("duplicate member".into());
        }
        self.total += size;
        self.items
            .push(json!({"name":name,"size":size,"directory":dir}));
        Ok(name.to_owned())
    }

    fn receive(
        &mut self,
        raw: &str,
        size: u64,
        dir: bool,
        input: &mut impl Read,
        dest: Option<&Path>,
    ) -> Result<()> {
        let name = self.add(raw, size, dir)?;
        if let Some(root) = dest {
            let path = root.join(name);
            if dir {
                fs::create_dir_all(path)?;
            } else {
                fs::create_dir_all(path.parent().ok_or("invalid parent")?)?;
                let mut out = File::create_new(path)?;
                copy_exact(input, &mut out, size)?;
                return Ok(());
            }
        }
        copy_exact(input, &mut io::sink(), size)
    }
}

fn copy_exact(input: &mut impl Read, output: &mut impl Write, size: u64) -> Result<()> {
    let mut limited = input.take(size);
    if io::copy(&mut limited, output)? != size || limited.into_inner().read(&mut [0u8; 1])? != 0 {
        return Err("member size mismatch".into());
    }
    Ok(())
}

fn send_files(
    q: &V,
    catalog: &mut Catalog,
    mut add: impl FnMut(&str, u64, File) -> Result<()>,
) -> Result<()> {
    let files = q["files"].as_array().ok_or("files")?;
    if files.is_empty() || files.len() > catalog.max_entries {
        return Err("files".into());
    }
    for item in files {
        let file = source(&item["path"])?;
        let size = file.metadata()?.len();
        let name = catalog.add(item["name"].as_str().ok_or("member name")?, size, false)?;
        add(&name, size, file)?;
    }
    Ok(())
}

fn write_tar<W: Write>(writer: W, q: &V, catalog: &mut Catalog) -> Result<W> {
    let mut tar = tar::Builder::new(writer);
    send_files(q, catalog, |name, size, file| {
        let mut header = tar::Header::new_gnu();
        header.set_size(size);
        header.set_mode(0o644);
        header.set_entry_type(tar::EntryType::Regular);
        let mut data = file.take(size);
        tar.append_data(&mut header, name, &mut data)?;
        if data.limit() != 0 || data.into_inner().read(&mut [0u8; 1])? != 0 {
            return Err("source changed".into());
        }
        Ok(())
    })?;
    Ok(tar.into_inner()?)
}

fn write_zip(writer: &mut Output, q: &V, catalog: &mut Catalog) -> Result<()> {
    let mut zip = zip::ZipWriter::new(writer);
    send_files(q, catalog, |name, size, mut file| {
        let opts = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated)
            .large_file(size >= (u32::MAX as u64) * 99 / 100);
        zip.start_file(name, opts)?;
        copy_exact(&mut file, &mut zip, size)
    })?;
    zip.finish()?;
    Ok(())
}

// Handle only bounded path metadata. In particular, never ask a tar library
// to unconditionally read a user-sized GNU/PAX extension into a Vec.
fn read_tar(reader: impl Read, catalog: &mut Catalog, dest: Option<&Path>) -> Result<()> {
    let mut archive = tar::Archive::new(reader);
    let mut override_name: Option<String> = None;
    let mut meta_bytes = 0;
    let mut root_seen = false;
    let mut extension = false;
    for entry in archive.entries()?.raw(true) {
        let mut entry = entry?;
        let kind = entry.header().entry_type();
        let size = entry.size();
        if kind.is_gnu_longname() || kind.is_pax_local_extensions() {
            if extension || size > BLOCK as u64 || size == 0 || size > METADATA_LIMIT - meta_bytes {
                return Err("invalid extended header".into());
            }
            extension = true;
            meta_bytes += size;
            if kind.is_gnu_longname() {
                let mut name = String::new();
                entry.read_to_string(&mut name)?;
                if name.len() as u64 != size {
                    return Err("short path record".into());
                }
                if name.ends_with('\0') {
                    name.pop();
                }
                override_name = Some(name);
            } else {
                for field in entry.pax_extensions()?.ok_or("pax fields")? {
                    let field = field?;
                    match field.key()? {
                        "path" if override_name.is_none() => {
                            override_name = Some(field.value()?.to_owned())
                        }
                        "path" | "linkpath" | "size" => return Err("ambiguous pax record".into()),
                        key if key.starts_with("GNU.sparse.") => return Err("sparse member".into()),
                        _ => {}
                    }
                }
            }
            continue;
        }
        if (!kind.is_file() && !kind.is_dir()) || entry.link_name_bytes().is_some() {
            return Err("links and special entries are not supported".into());
        }
        extension = false;
        let name = match override_name.take() {
            Some(n) => n,
            None => String::from_utf8(entry.path_bytes().into_owned())?,
        };
        if kind.is_dir() && matches!(name.as_str(), "." | "./") && size == 0 && !root_seen {
            root_seen = true;
            continue;
        }
        catalog.receive(&name, size, kind.is_dir(), &mut entry, dest)?;
    }
    if extension {
        return Err("orphan extension".into());
    }
    // tar::Archive stops on the first all-zero header. Consume the remaining
    // zero record(s) to validate the gzip trailer and reject concatenated data.
    let mut rest = archive.into_inner();
    let mut total = 0;
    let mut data = [0u8; 8192];
    loop {
        let n = rest.read(&mut data)?;
        if n == 0 {
            break;
        }
        total += n;
        if total > 1024 * 1024 || data[..n].iter().any(|&b| b != 0) {
            return Err("invalid tar trailer".into());
        }
    }
    if total < 512 || total % 512 != 0 {
        return Err("missing tar end markers".into());
    }
    Ok(())
}

// zip 4 builds an index keyed by name. Check the actual record count before
// allocation and compare it with that index to reject shadowed duplicates.
fn zip_directory(file: &mut File, limit: usize) -> Result<(u64, usize)> {
    fn word(data: &[u8], at: usize) -> u64 {
        u16::from_le_bytes(data[at..at + 2].try_into().unwrap()) as u64
    }
    fn dword(data: &[u8], at: usize) -> u64 {
        u32::from_le_bytes(data[at..at + 4].try_into().unwrap()) as u64
    }
    fn wide(data: &[u8], at: usize) -> u64 {
        u64::from_le_bytes(data[at..at + 8].try_into().unwrap())
    }
    let len = file.metadata()?.len();
    let start = len.saturating_sub(22 + 65535);
    file.seek(SeekFrom::Start(start))?;
    let mut footer = vec![0; (len - start) as usize];
    file.read_exact(&mut footer)?;
    let at = footer
        .windows(22)
        .rposition(|w| &w[..4] == b"PK\x05\x06")
        .ok_or("missing ZIP footer")?;
    let e = &footer[at..];
    if e.len() != 22 + word(e, 20) as usize || dword(e, 4) != 0 || word(e, 8) != word(e, 10) {
        return Err("unsupported ZIP footer".into());
    }
    let mut end = start + at as u64;
    let (mut count, mut bytes, mut offset) = (word(e, 10), dword(e, 12), dword(e, 16));
    if end >= 20 {
        let mut locator = [0; 20];
        file.seek(SeekFrom::Start(end - 20))?;
        file.read_exact(&mut locator)?;
        if &locator[..4] == b"PK\x06\x07" {
            if dword(&locator, 4) != 0 || dword(&locator, 16) != 1 {
                return Err("split ZIP".into());
            }
            let ptr = wide(&locator, 8);
            let mut ext = [0; 56];
            file.seek(SeekFrom::Start(ptr))?;
            file.read_exact(&mut ext)?;
            if &ext[..4] != b"PK\x06\x06"
                || wide(&ext, 16) != 0
                || wide(&ext, 24) != wide(&ext, 32)
                || wide(&ext, 4) != 44
                || ptr.checked_add(76) != Some(end)
            {
                return Err("invalid ZIP64".into());
            }
            count = wide(&ext, 32);
            bytes = wide(&ext, 40);
            offset = wide(&ext, 48);
            end = ptr;
        }
    }
    if count > limit as u64
        || bytes > METADATA_LIMIT
        || bytes < count * 46
        || offset.checked_add(bytes) != Some(end)
    {
        return Err("ZIP directory limit".into());
    }
    file.rewind()?;
    Ok((offset, count as usize))
}

fn read_zip(mut input: File, catalog: &mut Catalog, dest: Option<&Path>) -> Result<()> {
    let (start, count) = zip_directory(&mut input, catalog.max_entries)?;
    let mut archive = zip::ZipArchive::new(BufReader::new(input))?;
    if archive.len() != count
        || archive.offset() != 0
        || archive.central_directory_start() != start
        || archive.has_overlapping_files()?
    {
        return Err("inconsistent ZIP directory".into());
    }
    for idx in 0..archive.len() {
        let mut file = archive.by_index(idx)?;
        let dir = file.is_dir();
        let kind = file.unix_mode().unwrap_or_default() & 0o170000;
        if file.encrypted()
            || file.is_symlink()
            || (kind != 0 && kind != if dir { 0o040000 } else { 0o100000 })
        {
            return Err("unsupported ZIP member".into());
        }
        let name = std::str::from_utf8(file.name_raw())?.to_owned();
        catalog.receive(&name, file.size(), dir, &mut file, dest)?;
    }
    Ok(())
}

fn stream(input: impl Read, output: &mut impl Write, limit: u64) -> Result<u64> {
    let mut r = input.take(limit);
    let n = io::copy(&mut r, output)?;
    if r.into_inner().read(&mut [0; 1])? != 0 {
        return Err("byte limit".into());
    }
    Ok(n)
}

fn pack(raw: &V, format: &str, catalog: &mut Catalog, path: &Path) -> Result<()> {
    let mut out = Output {
        file: File::create_new(path)?,
        pos: 0,
        max: catalog.max_bytes,
    };
    match format {
        "zip" => write_zip(&mut out, raw, catalog)?,
        "tar" => {
            write_tar(&mut out, raw, catalog)?;
        }
        "tar.gz" => {
            write_tar(
                GzEncoder::new(&mut out, Compression::default()),
                raw,
                catalog,
            )?
            .finish()?;
        }
        _ => {
            let input = source(&raw["input"])?;
            let size = input.metadata()?.len();
            catalog.add("data", size, false)?;
            let mut source = input.take(size);
            if format == "gzip" {
                let mut encoder = GzEncoder::new(&mut out, Compression::default());
                io::copy(&mut source, &mut encoder)?;
                encoder.finish()?;
            } else {
                let mut encoder = brotli::CompressorReader::new(&mut source, BLOCK, 5, 22);
                io::copy(&mut encoder, &mut out)?;
            }
            if source.limit() != 0 || source.into_inner().read(&mut [0; 1])? != 0 {
                return Err("source changed".into());
            }
        }
    }
    out.flush()?;
    Ok(())
}

pub(super) fn io(q: &V) -> Result<V> {
    let format = match q["format"].as_str().ok_or("format")? {
        "zip" => "zip",
        "tar" => "tar",
        "tar.gz" | "tgz" => "tar.gz",
        "gzip" | "gz" => "gzip",
        "brotli" | "br" => "brotli",
        _ => return Err("unknown archive format".into()),
    };
    let op = q["op"].as_str().ok_or("op")?;
    let mut catalog = Catalog::new(q)?;
    let stage = match op {
        "pack" | "unpack" => Some(Stage::new(&q["output"])?),
        "list" => None,
        _ => return Err("unknown archive operation".into()),
    };
    let multi = matches!(format, "zip" | "tar" | "tar.gz");
    if op == "pack" {
        pack(
            q,
            format,
            &mut catalog,
            &stage.as_ref().ok_or("missing output")?.file(),
        )?;
    } else {
        let input = source(&q["input"])?;
        let dest = stage.as_ref().map(|s| s.dir.as_path());
        match format {
            "zip" => read_zip(input, &mut catalog, dest)?,
            "tar" => read_tar(BufReader::new(input), &mut catalog, dest)?,
            "tar.gz" => read_tar(MultiGzDecoder::new(input), &mut catalog, dest)?,
            _ => {
                let mut output: Box<dyn Write> = match &stage {
                    Some(stage) => Box::new(File::create_new(stage.file())?),
                    None => Box::new(io::sink()),
                };
                let n = if format == "gzip" {
                    stream(MultiGzDecoder::new(input), &mut output, catalog.max_bytes)?
                } else {
                    let mut reader = brotli::Decompressor::new(input, BLOCK);
                    let n = stream(&mut reader, &mut output, catalog.max_bytes)?;
                    if reader.into_inner().read(&mut [0; 1])? != 0 {
                        return Err("trailing brotli data".into());
                    }
                    n
                };
                output.flush()?;
                catalog.add("data", n, false)?;
            }
        }
    }
    if let Some(stage) = stage {
        stage.publish(op == "unpack" && multi)?;
    }
    Ok(
        json!({"format":format,"bytes":catalog.total,"count":catalog.items.len(),"items":catalog.items}),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Work(PathBuf);
    impl Work {
        fn new() -> Self {
            let temp = dunce::canonicalize(std::env::temp_dir()).unwrap();
            let dir = temp.join(format!("wang-archive-test-{}", hex::encode(random(12))));
            fs::create_dir(&dir).unwrap();
            Self(dir)
        }
        fn assert_clean(&self) {
            assert!(!self.0.join("out").exists());
            assert!(fs::read_dir(&self.0).unwrap().all(|e| !e
                .unwrap()
                .file_name()
                .to_string_lossy()
                .starts_with(".wang-archive-")));
        }
        fn reject(&self, format: &str, input: &Path) {
            for op in ["list", "unpack"] {
                let q = json!({"op":op,"format":format,"input":input,"output":self.0.join("out")});
                assert!(io(&q).is_err(), "accepted {op} for {format}");
                self.assert_clean();
            }
        }
    }
    impl Drop for Work {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn reject_ambiguous_members_and_conflicting_parents() {
        for bad in [
            "",
            ".",
            "..",
            "/tmp",
            "../x",
            "a/./b",
            "a/../b",
            "a//b",
            "x/",
            "C:/x",
            "\\\\host\\x",
            "a\\b",
            "a:x",
            "AUX.txt",
            "com1",
            "LPT9 .ext",
            "end.",
            "space ",
            "a\0b",
        ] {
            assert!(
                Catalog::new(&V::Null).unwrap().add(bad, 0, false).is_err(),
                "{bad:?}"
            );
        }
        for (a, b) in [
            ("file", "FILE"),
            ("x", "x/child"),
            ("x/child", "X"),
            ("a", "./a"),
        ] {
            let mut list = Catalog::new(&V::Null).unwrap();
            list.add(a, 1, false).unwrap();
            assert!(list.add(b, 1, false).is_err());
        }
    }

    #[test]
    fn reject_links_and_roll_back_earlier_members() {
        let work = Work::new();
        let path = work.0.join("fixture");
        for typ in [tar::EntryType::Symlink, tar::EntryType::Link] {
            let mut t = tar::Builder::new(File::create(&path).unwrap());
            let mut h = tar::Header::new_gnu();
            h.set_size(1);
            h.set_entry_type(tar::EntryType::Regular);
            t.append_data(&mut h, "first", &b"x"[..]).unwrap();
            h.set_size(0);
            h.set_entry_type(typ);
            t.append_link(&mut h, "second", "first").unwrap();
            t.finish().unwrap();
            drop(t);
            work.reject("tar", &path);
        }
        let mut z = zip::ZipWriter::new(File::create(&path).unwrap());
        let opts = zip::write::SimpleFileOptions::default();
        z.start_file("first", opts).unwrap();
        z.write_all(b"x").unwrap();
        z.add_symlink("second", "first", opts).unwrap();
        z.finish().unwrap();
        work.reject("zip", &path);
    }

    #[test]
    fn duplicate_zip_central_entries_cannot_hide_in_name_index() {
        let work = Work::new();
        let path = work.0.join("fixture.zip");
        let mut z = zip::ZipWriter::new(io::Cursor::new(Vec::new()));
        for name in ["a.txt", "b.txt"] {
            z.start_file(name, zip::write::SimpleFileOptions::default())
                .unwrap();
            z.write_all(b"text").unwrap();
        }
        let mut bytes = z.finish().unwrap().into_inner();
        let names = bytes
            .windows(5)
            .enumerate()
            .filter(|(_, w)| *w == b"b.txt")
            .map(|(n, _)| n)
            .collect::<Vec<_>>();
        assert_eq!(names.len(), 2);
        for n in names {
            bytes[n] = b'a';
        }
        fs::write(&path, bytes).unwrap();
        work.reject("zip", &path);
    }

    #[test]
    fn enforce_real_size_limits_and_remove_staging_on_damage() {
        let work = Work::new();
        let file = work.0.join("input");
        let archive = work.0.join("fixture");
        let out = work.0.join("out");
        let bytes = vec![5; 2 * BLOCK + 7];
        fs::write(&file, &bytes).unwrap();
        for format in ["tar", "tgz", "zip", "gz", "br"] {
            let multi = matches!(format, "tar" | "tgz" | "zip");
            let q = json!({"op":"pack","format":format,"input":file,"output":archive,
                "files":[{"name":"a","path":file},{"name":"b","path":file}]});
            io(&q).unwrap();
            let mut restore = json!({"op":"unpack","format":format,"input":archive,"output":out});
            let total = bytes.len() * if multi { 2 } else { 1 };
            restore["maxBytes"] = json!(total - 1);
            assert!(io(&restore).is_err());
            work.assert_clean();
            restore["maxBytes"] = json!(total);
            assert_eq!(io(&restore).unwrap()["bytes"], total);
            let recovered = if multi { out.join("b") } else { out.clone() };
            assert_eq!(fs::read(&recovered).unwrap(), bytes);
            assert!(io(&restore).is_err());
            assert_eq!(fs::read(&recovered).unwrap(), bytes);
            if multi {
                fs::remove_dir_all(&out).unwrap();
            } else {
                fs::remove_file(&out).unwrap();
            }
            let len = fs::metadata(&archive).unwrap().len();
            File::options()
                .write(true)
                .open(&archive)
                .unwrap()
                .set_len(len - 1)
                .unwrap();
            work.reject(format, &archive);
            fs::remove_file(&archive).unwrap();
        }
    }

    #[test]
    fn pack_refuses_partial_output_and_bad_limits() {
        let work = Work::new();
        let path = work.0.join("source");
        fs::write(&path, b"abc").unwrap();
        for format in ["tar", "tgz", "zip", "gz", "br"] {
            let mut q = json!({"op":"pack","format":format,"input":path,"output":work.0.join("out"),
                "files":[{"name":"a","path":path}]});
            for limit in [json!(0), json!(-1), json!(3), json!("3")] {
                q["maxBytes"] = limit;
                assert!(io(&q).is_err());
                work.assert_clean();
            }
        }
    }
}
