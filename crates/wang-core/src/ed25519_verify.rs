//! Exact byte-only Ed25519 verification. No publisher trust inference or signing.
const MAX_MESSAGE_BYTES: usize = 1_048_576;
pub(crate) fn verify_ed25519(key: &[u8], message: &[u8], signature: &[u8]) -> Result<bool, &'static str> {
    if key.len() != 32 { return Err("InvalidPublicKeyLength"); }
    if signature.len() != 64 { return Err("InvalidSignatureLength"); }
    if message.len() > MAX_MESSAGE_BYTES { return Err("MessageTooLarge"); }
    #[cfg(not(target_arch="wasm32"))]
    {
        use ring::signature::{UnparsedPublicKey, ED25519};
        Ok(UnparsedPublicKey::new(&ED25519,key).verify(message,signature).is_ok())
    }
    #[cfg(target_arch="wasm32")]
    { Err("Unsupported") }
}
pub(crate) fn value(key: &[u8], message: &[u8], signature: &[u8]) -> crate::value::Value {
    use crate::{types::{InlineSum, InlineVariant, SumPayload},value::Value};
    let (variant,payload)=match verify_ed25519(key,message,signature) {
        Ok(ok)=>(InlineVariant::Ok,Value::Bool(ok)),
        Err(kind)=>(InlineVariant::Err,Value::str(kind)),
    };
    Value::sum_value(InlineSum::Result(SumPayload::Bool,SumPayload::OwnedStr),variant,Some(&payload)).expect("checked Ed25519 Result<bool,string>")
}
#[cfg(all(test,not(target_arch="wasm32")))]
mod tests {
    use super::*;
    #[test]
    fn exact_rfc8032_empty_message_and_admission() {
        let key=hex::decode("d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a").unwrap();
        let mut signature=hex::decode("e5564300c360ac729086e2cc806e828a84877f1eb8e5d974d873e065224901555fb8821590a33bacc61e39701cf9b46bd25bf5f0595bbe24655141438e7a100b").unwrap();
        assert_eq!(verify_ed25519(&key,b"",&signature),Ok(true));
        assert_eq!(verify_ed25519(&key,b"x",&signature),Ok(false));
        assert_eq!(verify_ed25519(&key[..31],b"",&signature),Err("InvalidPublicKeyLength"));
        assert_eq!(verify_ed25519(&key,b"",&signature[..63]),Err("InvalidSignatureLength"));
        assert_eq!(verify_ed25519(&key,&vec![0;MAX_MESSAGE_BYTES+1],&signature),Err("MessageTooLarge"));
        signature[0]^=1;
        assert_eq!(verify_ed25519(&key,b"",&signature),Ok(false));
        assert_eq!(verify_ed25519(&[0;32],b"",&[0;64]),Ok(false));
    }
}
