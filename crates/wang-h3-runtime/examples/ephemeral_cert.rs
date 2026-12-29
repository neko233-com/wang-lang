// Disposable loopback fixture only. Generate *inside* isolated test VM;
// no private key mounted, imported or printed; no real identities.
use rcgen::{
    BasicConstraints, Certificate, CertificateParams, ExtendedKeyUsagePurpose, IsCa, KeyPair,
    KeyUsagePurpose,
};
use std::os::unix::fs::OpenOptionsExt;
use std::{error::Error, fs::OpenOptions, io::Write, path::Path};
use time::{Duration, OffsetDateTime};
fn write_new(path: &Path, data: &[u8]) -> Result<(), Box<dyn Error>> {
    let mut f = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)?;
    f.write_all(data)?;
    Ok(())
}
fn ca() -> Result<(Certificate, KeyPair), Box<dyn Error>> {
    let key = KeyPair::generate()?;
    let mut params = CertificateParams::default();
    let now = OffsetDateTime::now_utc();
    params.not_before = now - Duration::minutes(2);
    params.not_after = now + Duration::hours(1);
    params.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
    params.key_usages = vec![KeyUsagePurpose::KeyCertSign, KeyUsagePurpose::CrlSign];
    Ok((params.self_signed(&key)?, key))
}
fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<_> = std::env::args().collect();
    if args.len() != 2 {
        return Err("one newly created fixture directory required".into());
    }
    let dir = Path::new(&args[1]);
    if !dir.is_dir() {
        return Err("fixture directory missing".into());
    }
    let (root, root_key) = ca()?;
    let (untrusted, _) = ca()?;
    let key = KeyPair::generate()?;
    let mut params =
        CertificateParams::new(vec!["localhost".to_string(), "127.0.0.1".to_string()])?;
    let now = OffsetDateTime::now_utc();
    params.not_before = now - Duration::minutes(2);
    params.not_after = now + Duration::hours(1);
    params.key_usages = vec![KeyUsagePurpose::DigitalSignature];
    params.extended_key_usages = vec![ExtendedKeyUsagePurpose::ServerAuth];
    let certificate = params.signed_by(&key, &root, &root_key)?;
    write_new(&dir.join("ca.der"), root.der())?;
    write_new(&dir.join("untrusted.der"), untrusted.der())?;
    write_new(&dir.join("server.der"), certificate.der())?;
    write_new(&dir.join("server-key.der"), &key.serialize_der())?;
    println!("generated disposable loopback test certificates locally");
    Ok(())
}
