/* Compiler-owned Ed25519 shim. Exact checked-owned bytes only; no dynamic C authority. */
extern int64_t wang_result_new(int64_t tag,int64_t payload);
extern TWangStr *wang_str_new(const char *ptr,size_t len);
extern int32_t wang_secure_verify_ed25519(const uint8_t *, size_t, const uint8_t *, size_t, const uint8_t *, size_t);
static TWangStr *t_ed25519_bytes(int64_t handle) {
    TWangStr *value=(TWangStr *)(intptr_t)handle;
    if (!value || (value->owner && value->owner != value) || !value->data || value->owner_len!=0 || value->len>value->cap) return NULL;
    return value;
}
static int64_t t_ed25519_error(const char *kind) {
    size_t len=0; while (kind[len]) ++len;
    return wang_result_new(1,(int64_t)(intptr_t)wang_str_new(kind,len));
}
int64_t wang_crypto_verify_ed25519(int64_t k,int64_t m,int64_t s) {
    TWangStr *key=t_ed25519_bytes(k),*message=t_ed25519_bytes(m),*signature=t_ed25519_bytes(s);
    if (!key || !message || !signature) return t_ed25519_error("InvalidBytes");
    if (key->len!=32) return t_ed25519_error("InvalidPublicKeyLength");
    if (signature->len!=64) return t_ed25519_error("InvalidSignatureLength");
    if (message->len>1048576) return t_ed25519_error("MessageTooLarge");
    int32_t result=wang_secure_verify_ed25519((const uint8_t *)key->data,(size_t)key->len,(const uint8_t *)message->data,(size_t)message->len,(const uint8_t *)signature->data,(size_t)signature->len);
    if (result!=0 && result!=1) return t_ed25519_error("ProviderError");
    return wang_result_new(0,(int64_t)result);
}
