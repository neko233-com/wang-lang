//! Offline publisher example. The Player only receives the signed wire and public key.

use std::{
    ffi::OsStr,
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    path::{Path, PathBuf},
    process::ExitCode,
};

use ring::signature::{Ed25519KeyPair, KeyPair};
use wang_core::{
    hybrid::{
        image::MethodFlags,
        slab::WBC_ABI_VERSION,
        update::{
            signed::{
                TrustProvider, TrustedKey, UpdateSigningPolicy, MAX_WBC_UPDATE_PAYLOAD_BYTES,
            },
            VerifiedProtectedArchive,
        },
    },
    wanglib::ArchiveTarget,
};

const USAGE: &str = "sign_wbc_update ARCHIVE PRIVATE-PKCS8.der PRODUCT CHANNEL TARGET EPOCH SIGNED-OUTPUT [PUBLIC-KEY-OUTPUT]";
const MAX_KEY_BYTES: usize = 4096;

fn read_file(path: &Path, limit: usize, label: &str) -> Result<Vec<u8>, String> {
    let info = fs::symlink_metadata(path).map_err(|error| format!("{label}: {error}"))?;
    if !info.is_file() || info.len() == 0 || info.len() > limit as u64 {
        return Err(format!(
            "{label}: expected a regular file of 1..{limit} bytes"
        ));
    }
    let mut bytes = Vec::new();
    File::open(path)
        .and_then(|file| file.take((limit + 1) as u64).read_to_end(&mut bytes))
        .map_err(|error| format!("{label}: {error}"))?;
    if bytes.is_empty() || bytes.len() > limit {
        return Err(format!("{label}: input size changed or exceeded its limit"));
    }
    Ok(bytes)
}

fn output_path(path: &Path) -> io::Result<PathBuf> {
    let leaf = path
        .file_name()
        .ok_or_else(|| io::Error::other("missing output filename"))?;
    let parent = path
        .parent()
        .filter(|dir| !dir.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let output = fs::canonicalize(parent)?.join(leaf);
    match fs::symlink_metadata(&output) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(output),
        Err(error) => Err(error),
        Ok(_) => Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            "publisher output already exists",
        )),
    }
}

struct PendingOutput {
    pending: PathBuf,
    output: PathBuf,
}

impl PendingOutput {
    fn prepare(output: PathBuf, bytes: &[u8], slot: u32) -> io::Result<Self> {
        let pending =
            output.with_file_name(format!(".wang-publisher-{}-{slot}.tmp", std::process::id()));
        let mut file = OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&pending)?;
        let stage = Self { pending, output };
        let result = file.write_all(bytes).and_then(|()| file.sync_all());
        drop(file);
        result?;
        Ok(stage)
    }

    fn publish(&self) -> io::Result<()> {
        // The same-directory link makes the fully written file visible
        // without overwriting an existing output.
        fs::hard_link(&self.pending, &self.output)
    }
}

impl Drop for PendingOutput {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.pending);
    }
}

fn write_outputs(
    output: &Path,
    public_output: Option<&Path>,
    wire: &[u8],
    public: &[u8],
) -> io::Result<()> {
    let output = output_path(output)?;
    let public_output = public_output.map(output_path).transpose()?;
    if public_output.as_ref() == Some(&output) {
        return Err(io::Error::other(
            "signed and public-key outputs must differ",
        ));
    }
    let signed = PendingOutput::prepare(output, wire, 1)?;
    let public = public_output
        .map(|path| PendingOutput::prepare(path, public, 2))
        .transpose()?;
    if let Some(public) = &public {
        public.publish()?;
    }
    if let Err(error) = signed.publish() {
        if let Some(public) = &public {
            let _ = fs::remove_file(&public.output);
        }
        return Err(error);
    }
    Ok(())
}

fn text(value: &OsStr) -> Result<&str, &'static str> {
    value.to_str().ok_or("expected UTF-8 publisher arguments")
}

fn run(args: &[impl AsRef<OsStr>]) -> Result<(), String> {
    let [archive, key, product, channel, target, epoch, output, optional @ ..] = args else {
        return Err(USAGE.into());
    };
    if optional.len() > 1 {
        return Err(USAGE.into());
    }
    let product = text(product.as_ref())?;
    let channel = text(channel.as_ref())?;
    let target = ArchiveTarget::parse_library_option(text(target.as_ref())?)?;
    let epoch = text(epoch.as_ref())?
        .parse::<u64>()
        .ok()
        .filter(|value| *value > 0)
        .ok_or("security epoch must be a positive u64")?;
    let payload = read_file(
        Path::new(archive.as_ref()),
        MAX_WBC_UPDATE_PAYLOAD_BYTES,
        "WBC archive",
    )?;
    let key = {
        let der = read_file(Path::new(key.as_ref()), MAX_KEY_BYTES, "publisher key")?;
        // Standalone OpenSSL PKCS#8 v1 omits the public key. Ring derives
        // it from the seed and checks the embedded public key when present.
        Ed25519KeyPair::from_pkcs8_maybe_unchecked(&der)
            .map_err(|_| "expected an Ed25519 PKCS#8 DER private key")?
    };
    let public: [u8; 32] = key
        .public_key()
        .as_ref()
        .try_into()
        .expect("Ed25519 public key length");
    let policy = UpdateSigningPolicy::new(public, product, channel, target)
        .map_err(|error| format!("publisher audience: {error:?}"))?;
    let mut wire = policy
        .transcript(epoch, WBC_ABI_VERSION, &payload)
        .map_err(|error| format!("publisher wire: {error:?}"))?;
    wire.extend_from_slice(key.sign(&wire).as_ref());
    let mut trust = TrustProvider::new();
    trust
        .add_key(
            TrustedKey::new(public, product, channel, target)
                .map_err(|error| format!("publisher key: {error:?}"))?,
        )
        .map_err(|error| format!("publisher key: {error:?}"))?;
    let verified = VerifiedProtectedArchive::verify(&trust, &wire, target)
        .map_err(|error| error.to_string())?;
    let image = verified.image();
    if image
        .image
        .methods
        .iter()
        .any(|method| method.flags.contains(MethodFlags::NATIVE))
        || image
            .required_capabilities
            .iter()
            .any(|name| matches!(name.as_str(), "Ffi" | "NativePointer"))
    {
        return Err("protected WBC updates cannot call native code".into());
    }
    write_outputs(
        Path::new(output.as_ref()),
        optional.first().map(|path| Path::new(path.as_ref())),
        &wire,
        &public,
    )
    .map_err(|error| format!("publish signed update: {error}"))
}

fn main() -> ExitCode {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
