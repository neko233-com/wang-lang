//! Player-owned, single-writer custody for a published WBC update.

use std::cell::Cell;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};
use wang_core::hybrid::abi::{AbiSignature, ImageId};
use wang_core::hybrid::image::{ExportKind, MethodFlags, TypeDef, TypeRef};
use wang_core::hybrid::update::signed::{TrustProvider, TrustedKey, MAX_WBC_UPDATE_PAYLOAD_BYTES};
use wang_core::hybrid::update::{RollbackStore, RollbackStoreError, VerifiedProtectedArchive};
use wang_core::hybrid::Lib2Image;
use wang_core::wanglib::ArchiveTarget;

pub(crate) const MAX_WIRE: usize = MAX_WBC_UPDATE_PAYLOAD_BYTES + 256;

pub(crate) struct ArchiveSurface {
    target: ArchiveTarget,
    image: ImageId,
    compiler_abi: u32,
    required_capabilities: Vec<String>,
    exports: Vec<MethodSurface>,
    types: Vec<TypeDef>,
    native_externs: bool,
}

#[derive(PartialEq, Eq)]
struct MethodSurface {
    name: String,
    abi: AbiSignature,
    params: Vec<TypeRef>,
    result: TypeRef,
    opaque_result:u8,
}

impl ArchiveSurface {
    pub(crate) fn from_image(image: &Lib2Image) -> Self {
        let methods = image
            .image
            .methods
            .iter()
            .map(|m| (m.handle.0, m))
            .collect::<std::collections::BTreeMap<_, _>>();
        let exports = image
            .image
            .exports
            .iter()
            .filter_map(|export| {
                if export.kind != ExportKind::Method {
                    return None;
                }
                let method = methods.get(&export.handle)?;
                Some(MethodSurface {
                    name: export.name.clone(),
                    abi: method.abi.clone(),
                    params: method.params.clone(),
                    result: method.ret.clone(),
                    opaque_result:wang_core::hybrid::embed_call::opaque_result_bits(method),
                })
            })
            .collect();
        Self {
            target: image.target,
            image: image.image.image_id,
            compiler_abi: image.image.compiler_abi,
            required_capabilities: image.required_capabilities.clone(),
            exports,
            types: image.image.types.clone(),
            native_externs: image
                .image
                .methods
                .iter()
                .any(|m| m.flags.contains(MethodFlags::NATIVE)),
        }
    }

    pub(crate) fn host_target(&self) -> Result<ArchiveTarget, String> {
        let expected = if cfg!(target_os = "ios") {
            ArchiveTarget::Ios
        } else if cfg!(target_os = "android") {
            ArchiveTarget::Android
        } else if cfg!(any(
            target_os = "macos",
            target_os = "windows",
            target_os = "linux"
        )) {
            ArchiveTarget::Server
        } else {
            return Err("signed updates are unavailable on this host target".into());
        };
        if self.target != expected || self.native_externs {
            return Err(
                "signed update base requires the host archive target and an interpreter-only API"
                    .into(),
            );
        }
        Ok(expected)
    }

    pub(crate) fn check_candidate(
        &self,
        image: &Lib2Image,
        host_values_live: bool,
    ) -> Result<Self, String> {
        let candidate = Self::from_image(image);
        if candidate.image != self.image || candidate.compiler_abi != self.compiler_abi {
            return Err("signed update changed archive identity or compiler ABI".into());
        }
        if candidate.native_externs
            || candidate.required_capabilities.iter().any(|capability| {
                !self.required_capabilities.contains(capability)
                    || matches!(capability.as_str(), "Ffi" | "NativePointer")
            })
        {
            return Err(
                "signed update expanded host capabilities or declares native externs".into(),
            );
        }
        let offered = candidate
            .exports
            .iter()
            .map(|method| (&method.name, method))
            .collect::<std::collections::BTreeMap<_, _>>();
        if offered.len() != self.exports.len()
            || self
                .exports
                .iter()
                .any(|method| offered.get(&method.name) != Some(&method))
        {
            return Err("signed update changed the reviewed exported method set".into());
        }
        if host_values_live && self.types != candidate.types {
            return Err(
                "signed update changed the object types while the host retains value handles"
                    .into(),
            );
        }
        Ok(candidate)
    }
}

pub(crate) struct SignedUpdateState {
    trust: TrustProvider,
    target: ArchiveTarget,
    path: PathBuf,
    _lease: File,
    epoch: u64,
    digest: Option<[u8; 32]>,
}

impl SignedUpdateState {
    pub(crate) fn open(
        key: [u8; 32],
        product: &str,
        channel: &str,
        target: ArchiveTarget,
        state_directory: &Path,
        minimum_epoch: u64,
    ) -> Result<(Self, Option<Vec<u8>>), String> {
        if minimum_epoch == 0 || !state_directory.is_absolute() {
            return Err(
                "expected a nonzero base epoch and an absolute app-private state directory".into(),
            );
        }
        let mut trust = TrustProvider::new();
        trust
            .add_key(
                TrustedKey::new(key, product, channel, target)
                    .map_err(|error| format!("invalid signed update audience: {error:?}"))?,
            )
            .map_err(|error| format!("invalid signed update trust: {error:?}"))?;
        let directory = fs::canonicalize(state_directory).map_err(|e| e.to_string())?;
        if !directory.is_dir() {
            return Err("signed update state path is not a directory".into());
        }
        let prefix = format!(
            "wang-{}-{}-{}-{}",
            product.len(),
            product,
            channel,
            target.tag()
        );
        let lock_path = directory.join(format!("{prefix}.lock"));
        check_optional_file(&lock_path).map_err(|e| e.to_string())?;
        let lease = OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(&lock_path)
            .map_err(|e| e.to_string())?;
        lease
            .try_lock()
            .map_err(|error| format!("signed update store already owned: {error}"))?;
        let path = directory.join(format!("{prefix}.signed-wbc"));
        let mut state = Self {
            trust,
            target,
            path,
            _lease: lease,
            epoch: minimum_epoch,
            digest: None,
        };
        let pending = state.path.with_extension("pending");
        if check_optional_file(&pending).map_err(|e| e.to_string())? {
            fs::remove_file(pending).map_err(|e| e.to_string())?;
        }
        let Some(cache) = state.read()? else {
            return Ok((state, None));
        };
        let epoch = state.authenticate(&cache)?.epoch();
        if epoch < minimum_epoch {
            // A newly shipped base may supersede a previously accepted update.
            return Ok((state, None));
        }
        state.record(epoch, &cache);
        Ok((state, Some(cache)))
    }

    fn read(&self) -> Result<Option<Vec<u8>>, String> {
        if !check_optional_file(&self.path).map_err(|error| error.to_string())? {
            return Ok(None);
        }
        let mut data = Vec::new();
        File::open(&self.path)
            .map_err(|e| e.to_string())?
            .take((MAX_WIRE + 1) as u64)
            .read_to_end(&mut data)
            .map_err(|e| e.to_string())?;
        if data.len() > MAX_WIRE || data.is_empty() {
            return Err("signed update cache size is invalid".into());
        }
        Ok(Some(data))
    }

    pub(crate) fn authenticate<'b>(
        &self,
        wire: &'b [u8],
    ) -> Result<VerifiedProtectedArchive<'b>, String> {
        VerifiedProtectedArchive::verify(&self.trust, wire, self.target).map_err(|e| e.to_string())
    }

    pub(crate) fn store<'a>(
        &'a self,
        wire: &'a [u8],
        epoch: u64,
    ) -> Result<InstallStore<'a>, String> {
        let same_wire = self.digest == Some(Sha256::digest(wire).into());
        if epoch < self.epoch || (epoch == self.epoch && !same_wire) {
            return Err(
                "signed update epoch must advance unless the accepted wire is identical".into(),
            );
        }
        Ok(InstallStore {
            state: self,
            wire,
            same_wire,
            published: Cell::new(false),
        })
    }

    pub(crate) fn record(&mut self, epoch: u64, wire: &[u8]) {
        self.epoch = epoch;
        self.digest = Some(Sha256::digest(wire).into());
    }

    pub(crate) fn epoch(&self) -> u64 {
        self.epoch
    }
}

fn check_optional_file(path: &Path) -> io::Result<bool> {
    match fs::symlink_metadata(path) {
        Ok(info) if info.is_file() && !info.is_symlink() => Ok(true),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(error),
        Ok(_) => Err(io::Error::other(
            "signed update storage entry is not a regular file",
        )),
    }
}

pub(crate) struct InstallStore<'a> {
    state: &'a SignedUpdateState,
    wire: &'a [u8],
    pub(crate) same_wire: bool,
    pub(crate) published: Cell<bool>,
}

impl RollbackStore for InstallStore<'_> {
    fn load(&self) -> Result<u64, RollbackStoreError> {
        Ok(self.state.epoch)
    }

    fn commit(&self, _epoch: u64) -> Result<(), RollbackStoreError> {
        if self.same_wire {
            return Ok(());
        }
        let pending = self.state.path.with_extension("pending");
        let commit = || -> io::Result<()> {
            #[cfg(unix)]
            let directory = File::open(
                self.state
                    .path
                    .parent()
                    .expect("initialized private directory"),
            )?;
            let mut file = OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&pending)?;
            if let Err(error) = file.write_all(self.wire).and_then(|_| file.sync_all()) {
                drop(file);
                let _ = fs::remove_file(&pending);
                return Err(error);
            }
            drop(file);
            if let Err(error) = fs::rename(&pending, &self.state.path) {
                let _ = fs::remove_file(&pending);
                return Err(error);
            }
            // Once the rename is observable, failures require a closed engine
            // until a new process re-authenticates the authoritative wire.
            self.published.set(true);
            #[cfg(unix)]
            directory.sync_all()?;
            Ok(())
        };
        commit().map_err(|error| RollbackStoreError::Io(error.to_string()))
    }
}
