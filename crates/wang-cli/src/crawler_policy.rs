//! Optional, public metadata beside a native executable. Nothing here grants
//! protection against a client that already possesses the binary.
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

#[derive(clap::Args)]
pub(crate) struct Policy {
    /// Write robots.txt asking known AI crawlers to stay out (advisory only).
    #[arg(long, conflicts_with = "robots_txt")]
    no_ai: bool,
    /// Copy an explicit UTF-8 .txt file as robots.txt beside the native binary.
    #[arg(long, value_name = "FILE")]
    robots_txt: Option<PathBuf>,
    /// Ship additional public terms as AI-USE.txt beside the native binary.
    #[arg(long, value_name = "FILE")]
    agent_policy: Option<PathBuf>,
}

const ROBOTS:&str = "User-agent: *\nContent-Signal: ai-train=no, ai-input=no\n\nUser-agent: GPTBot\nUser-agent: OAI-SearchBot\nUser-agent: ChatGPT-User\nUser-agent: ClaudeBot\nUser-agent: Claude-User\nUser-agent: CCBot\nUser-agent: Google-Extended\nUser-agent: Bytespider\nUser-agent: Amazonbot\nDisallow: /\n";
const LIMIT: u64 = 500 * 1024;

fn load(path: &Path) -> Result<Vec<u8>, String> {
    if !path
        .extension()
        .is_some_and(|s| s.eq_ignore_ascii_case("txt"))
        || !path
            .symlink_metadata()
            .is_ok_and(|m| m.is_file() && m.len() <= LIMIT)
    {
        return Err("crawler policy must be a regular .txt file of at most 500 KiB".into());
    }
    let mut bytes = Vec::new();
    fs::File::open(path)
        .and_then(|f| f.take(LIMIT + 1).read_to_end(&mut bytes))
        .map_err(|e| e.to_string())?;
    if bytes.len() > LIMIT as usize
        || bytes.contains(&0)
        || !std::str::from_utf8(&bytes).is_ok_and(|s| !s.trim().is_empty())
    {
        return Err("expected a nonempty UTF-8 text policy without NULs".into());
    }
    Ok(bytes)
}

fn exists(path: &Path, bytes: &[u8]) -> Result<bool, String> {
    match path.symlink_metadata() {
        Ok(m) if m.is_file() && m.len() == bytes.len() as u64 && load(path)? == bytes => Ok(true),
        Ok(_) => Err(format!("refusing to overwrite {}", path.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e.to_string()),
    }
}

impl Policy {
    pub(crate) fn requested(&self) -> bool {
        self.no_ai || self.robots_txt.is_some() || self.agent_policy.is_some()
    }

    pub(crate) fn run(
        self,
        input: &Path,
        out: Option<&Path>,
        supported: bool,
        build: impl FnOnce() -> Result<(), String>,
    ) -> Result<(), String> {
        if !self.requested() {
            return build();
        }
        if !supported {
            return Err(
                "crawler policy requires an ordinary native build of a single executable".into(),
            );
        }
        let dir = match out {
            Some(p) => p.to_path_buf(),
            None => crate::Project::discover(input)?.root.join("build"),
        };
        let mut files = Vec::new();
        if self.no_ai {
            files.push((dir.join("robots.txt"), ROBOTS.as_bytes().to_vec()));
        }
        if let Some(path) = self.robots_txt {
            files.push((dir.join("robots.txt"), load(&path)?));
        }
        if let Some(path) = self.agent_policy {
            files.push((dir.join("AI-USE.txt"), load(&path)?));
        }
        for (path, bytes) in &files {
            exists(path, bytes)?;
        }
        build()?;
        for (path, bytes) in files {
            if exists(&path, &bytes)? {
                continue;
            }
            let mut file = fs::File::create_new(&path)
                .map_err(|e| format!("cannot create {}: {e}", path.display()))?;
            file.write_all(&bytes)
                .and_then(|_| file.flush())
                .map_err(|e| e.to_string())?;
        }
        Ok(())
    }
}
