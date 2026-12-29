//! Bounded OS entropy. No deterministic or application-PRNG fallback.
const MAX_SECURE_RANDOM_BYTES: i64 = 65_536;

fn checked_fill(
    count: i64,
    provider: impl FnOnce(&mut [u8]) -> Result<(), ()>,
) -> Result<Vec<u8>, &'static str> {
    if !(1..=MAX_SECURE_RANDOM_BYTES).contains(&count) {
        return Err("InvalidLength");
    }
    let mut bytes = Vec::new();
    bytes.try_reserve_exact(count as usize).map_err(|_| "EntropyUnavailable")?;
    bytes.resize(count as usize, 0);
    if provider(&mut bytes).is_err() {
        // Never expose partial entropy. No physical-memory zeroization claim.
        bytes.fill(0);
        return Err("EntropyUnavailable");
    }
    Ok(bytes)
}

pub(crate) fn secure_random_bytes(count: i64) -> Result<Vec<u8>, &'static str> {
    if !(1..=MAX_SECURE_RANDOM_BYTES).contains(&count) {
        return Err("InvalidLength");
    }
    #[cfg(any(target_os="linux", target_os="macos", target_os="windows"))]
    {
        use rand::RngCore;
        checked_fill(count, |bytes| rand::rngs::OsRng.try_fill_bytes(bytes).map_err(|_| ()))
    }
    #[cfg(not(any(target_os="linux", target_os="macos", target_os="windows")))]
    { Err("Unsupported") }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_admission_and_partial_provider_failure() {
        for bad in [i64::MIN, -1, 0, 65_537, i64::MAX] {
            assert_eq!(checked_fill(bad, |_| panic!("invalid count crossed provider boundary")), Err("InvalidLength"));
        }
        assert_eq!(checked_fill(32, |bytes| { bytes[..7].fill(0xa5); Err(()) }), Err("EntropyUnavailable"));
        for valid in [1,32,65_536] {
            let result = checked_fill(valid, |bytes| { bytes.fill(0x5a); Ok(()) }).unwrap();
            assert_eq!(result.len(), valid as usize);
            assert!(result.iter().all(|&byte| byte==0x5a));
        }
    }
    #[test]
    #[cfg(any(target_os="linux",target_os="macos",target_os="windows"))]
    fn actual_desktop_os_provider_length_and_independent_owned_values() {
        for size in [1,32,65_536] {
            assert_eq!(secure_random_bytes(size).unwrap().len(),size as usize);
        }
        let a=secure_random_bytes(32).unwrap();
        let mut b=secure_random_bytes(32).unwrap();
        assert_ne!(a,b); // smoke, not a statistical or security proof
        let observed=a.clone();
        b.fill(0);
        assert_eq!(observed,a);
    }
}

pub(crate) fn secure_random_value(count:i64)->crate::value::Value {
    use crate::types::{InlineSum, InlineVariant, SumPayload};
    use crate::value::Value;
    let layout=InlineSum::Result(SumPayload::OwnedBytes,SumPayload::OwnedStr);
    let (variant,payload)=match secure_random_bytes(count) {
        Ok(bytes)=>(InlineVariant::Ok,Value::bytes(bytes)),
        Err(kind)=>(InlineVariant::Err,Value::str(kind)),
    };
    Value::sum_value(layout,variant,Some(&payload)).expect("checked secure random Result<bytes,string> layout")
}
