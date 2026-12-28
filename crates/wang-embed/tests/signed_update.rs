#![cfg(feature = "publisher-archives")]

mod support;

use std::fs;
use std::path::Path;
use std::ptr;

use ring::signature::{Ed25519KeyPair, KeyPair};
use support::wbc_single;
use wang_core::hybrid::slab::WBC_ABI_VERSION;
use wang_core::hybrid::update::signed::UpdateSigningPolicy;
use wang_core::hybrid::Lib2Image;
use wang_core::wanglib::ArchiveTarget;
use wang_embed::*;

const BASE: &str =
    "hot var count:int64=0; pub fn step()->int64 { count+=1; return count; } fn main(){}";
const NEXT: &str =
    "hot var count:int64=0; pub fn step()->int64 { count+=3; return count; } fn main(){}";
const BAD_LAYOUT: &str =
    "hot var count:string=\"abc\"; pub fn step()->int64 { return count.Len(); } fn main(){}";

struct Engine(*mut WangEngine);

impl Engine {
    fn open(archive: &[u8]) -> Self {
        let mut engine = ptr::null_mut();
        assert_eq!(
            unsafe { wang_embed_init(&WangConfig::default(), &mut engine) },
            0
        );
        assert_eq!(
            wang_embed_load_bytecode(engine, archive.as_ptr(), archive.len()),
            0
        );
        Self(engine)
    }

    fn protect(&self, root: &Path, key: &Ed25519KeyPair, minimum_epoch: u64) -> i32 {
        let path = root.to_str().unwrap().as_bytes();
        let public = key.public_key().as_ref();
        let config = WangProtectedUpdateConfig {
            struct_size: std::mem::size_of::<WangProtectedUpdateConfig>() as u32,
            reserved: 0,
            minimum_epoch,
            public_key: public.as_ptr(),
            public_key_len: public.len(),
            product: b"blackengine-fixture".as_ptr().cast(),
            product_len: b"blackengine-fixture".len(),
            channel: b"stable".as_ptr().cast(),
            channel_len: b"stable".len(),
            state_directory: path.as_ptr().cast(),
            state_directory_len: path.len(),
        };
        unsafe { wang_embed_enable_signed_updates(self.0, &config) }
    }

    fn step(&self) -> i64 {
        let mut out = WangValue::default();
        assert_eq!(
            wang_embed_call(
                self.0,
                ptr::null(),
                0,
                b"step".as_ptr().cast(),
                4,
                ptr::null(),
                0,
                &mut out
            ),
            0
        );
        out.i
    }

    fn apply(&self, wire: &[u8]) -> i32 {
        wang_embed_apply_signed_update(self.0, wire.as_ptr(), wire.len())
    }

    fn epoch(&self) -> u64 {
        wang_embed_signed_update_epoch(self.0)
    }

    fn invoke(&self, name: &str, args: &[WangValue]) -> WangValue {
        let mut out = WangValue::default();
        assert_eq!(
            wang_embed_call(
                self.0,
                ptr::null(),
                0,
                name.as_ptr().cast(),
                name.len(),
                args.as_ptr(),
                args.len(),
                &mut out
            ),
            0
        );
        out
    }

    fn message(&self) -> &str {
        unsafe { (&*self.0).last_message() }
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        wang_embed_shutdown(self.0);
    }
}

fn sign(
    key: &Ed25519KeyPair,
    product: &str,
    target: ArchiveTarget,
    epoch: u64,
    abi: u32,
    payload: &[u8],
) -> Vec<u8> {
    let public = key.public_key().as_ref().try_into().unwrap();
    let policy = UpdateSigningPolicy::new(public, product, "stable", target).unwrap();
    let mut wire = policy.transcript(epoch, abi, payload).unwrap();
    wire.extend_from_slice(key.sign(&wire).as_ref());
    wire
}

#[test]
fn signed_updates_keep_live_state_reject_untrusted_candidates_and_recover_wire() {
    let root = std::env::temp_dir().join(format!("wang-embed-signed-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let key = Ed25519KeyPair::from_seed_unchecked(&[61; 32]).unwrap();
    let make = |epoch, archive: &[u8]| {
        sign(
            &key,
            "blackengine-fixture",
            ArchiveTarget::Server,
            epoch,
            WBC_ABI_VERSION,
            archive,
        )
    };
    let base = wbc_single(BASE);
    let next = wbc_single(NEXT);
    let bad = wbc_single(BAD_LAYOUT);
    let wire = make(2, &next);
    {
        let previously_replaced = Engine::open(&base);
        assert_eq!(
            wang_embed_load_bytecode(previously_replaced.0, base.as_ptr(), base.len()),
            0
        );
        assert_ne!(previously_replaced.protect(&root, &key, 1), 0);
    }
    if let Some(directory) = std::env::var_os("WANG_EMBED_SIGNED_FIXTURE_DIR") {
        // Explicit hand-off to the independent native ABI fixture. The
        // publisher seed and resulting wires are only test materials.
        let directory = Path::new(&directory);
        fs::write(directory.join("base.wanglib"), &base).unwrap();
        fs::write(directory.join("candidate.signed-wbc"), &wire).unwrap();
        fs::write(
            directory.join("publisher-test.public"),
            key.public_key().as_ref(),
        )
        .unwrap();
    }
    {
        let game = Engine::open(&base);
        assert_eq!(game.protect(&root, &key, 1), 0);
        assert_eq!(game.epoch(), 1);
        let concurrent = Engine::open(&base);
        assert_ne!(concurrent.protect(&root, &key, 1), 0);
        assert_eq!(game.step(), 1);
        assert_ne!(game.apply(&next), 0, "raw archive");
        assert_ne!(
            wang_embed_hot_reload(game.0, next.as_ptr(), next.len()),
            0,
            "raw FFI"
        );
        assert_ne!(game.apply(&make(2, &bad)), 0, "incompatible state");
        assert_eq!(game.epoch(), 1);
        assert_eq!(game.step(), 2);
        assert_eq!(game.apply(&wire), 0);
        assert_eq!(game.epoch(), 2);
        assert_eq!(game.step(), 5);
        assert_eq!(game.apply(&wire), 0, "byte-identical replay");
        assert_ne!(game.apply(&make(1, &base)), 0, "rollback");
        assert_ne!(game.apply(&make(2, &base)), 0, "epoch collision");
        assert_ne!(
            game.apply(&sign(
                &key,
                "another-game",
                ArchiveTarget::Server,
                3,
                WBC_ABI_VERSION,
                &next
            )),
            0
        );
        assert_ne!(
            game.apply(&sign(
                &key,
                "blackengine-fixture",
                ArchiveTarget::Ios,
                3,
                WBC_ABI_VERSION,
                &next
            )),
            0
        );
        assert_ne!(
            game.apply(&sign(
                &key,
                "blackengine-fixture",
                ArchiveTarget::Server,
                3,
                99,
                &next
            )),
            0
        );
        let mut mismatched = Lib2Image::decode(&next).unwrap();
        mismatched.target = ArchiveTarget::Ios;
        assert_ne!(game.apply(&make(3, &mismatched.encode().unwrap())), 0);
        assert!(game.message().contains("E_UPDATE_TARGET"));
        let mut altered = make(3, &next);
        let end = altered.len() - 1;
        altered[end] ^= 1;
        assert_ne!(game.apply(&altered), 0, "changed signature");
        assert_eq!(game.step(), 8);
    }
    {
        let restarted = Engine::open(&base);
        assert_eq!(restarted.protect(&root, &key, 1), 0);
        assert_eq!(restarted.epoch(), 2);
        assert_eq!(
            restarted.step(),
            3,
            "committed code recovered with fresh VM state"
        );
    }
    {
        let reviewed_newer_base = Engine::open(&base);
        assert_eq!(reviewed_newer_base.protect(&root, &key, 3), 0);
        assert_eq!(reviewed_newer_base.epoch(), 3);
        assert_eq!(reviewed_newer_base.step(), 1);
        assert_ne!(reviewed_newer_base.apply(&wire), 0);
    }
    let path = root.join("wang-19-blackengine-fixture-stable-server.signed-wbc");
    let mut cache = fs::read(&path).unwrap();
    cache[0] ^= 1;
    fs::write(path, cache).unwrap();
    {
        let locked = Engine::open(&base);
        assert_ne!(locked.protect(&root, &key, 1), 0, "tampered cache");
        assert_eq!(locked.epoch(), 0);
        assert_ne!(locked.apply(&wire), 0);
        let mut out = WangValue::default();
        assert_ne!(
            wang_embed_call(
                locked.0,
                ptr::null(),
                0,
                b"step".as_ptr().cast(),
                4,
                ptr::null(),
                0,
                &mut out
            ),
            0
        );
        assert_eq!(out.kind, WangValueKind::Void as i32);
    }
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn compatible_player_keeps_pinned_session_and_rejects_live_layout_change() {
    let root =
        std::env::temp_dir().join(format!("wang-embed-signed-session-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let key = Ed25519KeyPair::from_seed_unchecked(&[71; 32]).unwrap();
    let build = |step, extra_field, extra_init| {
        wbc_single(&format!(
            r#"
        pub class Session {{ score:int64; cache:Map<string,int64>; {extra_field} }}
        pub fn project_create()->Session {{ return new Session{{score:10,cache:Map.New(){extra_init}}}; }}
        pub fn project_frame_api()->int64 {{ return 1; }}
        pub fn project_frame(s:Session)->int64 {{
            s.score+={step};
            const count=s.cache.GetOr("steps",0)+1;
            s.cache.Set("steps",count);
            return s.score*100+count;
        }}
        fn main(){{}}
    "#
        ))
    };
    let base = build(1, "", "");
    let next = build(3, "", "");
    let new_layout = build(9, "other:int64;", ",other:0");
    let sign_game = |epoch, archive: &[u8]| {
        sign(
            &key,
            "blackengine-fixture",
            ArchiveTarget::Server,
            epoch,
            WBC_ABI_VERSION,
            archive,
        )
    };
    if let Some(directory) = std::env::var_os("WANG_EMBED_SIGNED_FIXTURE_DIR") {
        let directory = Path::new(&directory);
        fs::write(directory.join("player-base.wanglib"), &base).unwrap();
        fs::write(directory.join("player-next.wanglib"), &next).unwrap();
        fs::write(directory.join("player-new-layout.wanglib"), &new_layout).unwrap();
        fs::write(
            directory.join("player-candidate.signed-wbc"),
            sign_game(2, &next),
        )
        .unwrap();
        fs::write(
            directory.join("player-incompatible.signed-wbc"),
            sign_game(3, &new_layout),
        )
        .unwrap();
        fs::write(
            directory.join("player-test.public"),
            key.public_key().as_ref(),
        )
        .unwrap();
    }
    {
        let game = Engine::open(&base);
        assert_eq!(game.protect(&root, &key, 1), 0);
        assert_eq!(game.invoke("project_frame_api", &[]).i, 1);
        game.invoke("project_create", &[]);
        let session = wang_embed_result_handle(game.0);
        assert_ne!(session, 0);
        let argument = WangValue {
            kind: WangValueKind::Handle as i32,
            u: session,
            ..WangValue::default()
        };
        let frame = || game.invoke("project_frame", &[argument]).i;
        assert_eq!(frame(), 1101);

        let pending = root.join("wang-19-blackengine-fixture-stable-server.pending");
        fs::create_dir(&pending).unwrap();
        assert_ne!(game.apply(&sign_game(2, &next)), 0);
        assert_eq!(game.epoch(), 1);
        assert_eq!(
            frame(),
            1202,
            "state and old code survive a refused durable commit"
        );
        fs::remove_dir(pending).unwrap();
        assert_eq!(game.apply(&sign_game(2, &next)), 0);
        assert_eq!(game.invoke("project_frame_api", &[]).i, 1);
        assert_eq!(
            frame(),
            1503,
            "new code receives the same pinned host session"
        );
        assert_ne!(game.apply(&sign_game(3, &new_layout)), 0);
        assert!(
            game.message().contains("host retains value handles"),
            "{}",
            game.message()
        );
        assert_eq!(game.epoch(), 2);
        assert_eq!(frame(), 1804);
        assert_eq!(wang_embed_value_release(game.0, session), 0);
    }
    fs::remove_dir_all(root).unwrap();
}
