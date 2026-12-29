use super::*;

const SITE: &str = "https://example.invalid/team/repo";
const TAG: &str = "refs/tags/libs/math/v1.2.3";
const TREE: [u8; 32] = [0x31; 32];
// Independently written digest over the documented bounded transcript,
// deliberately not calculated from the supplied claims in this test.
const APPROVED: &str = "0c040ad0e08b98b4026000910b793062f163f32d6d4173d14b85a3d0a57415d6";

fn pinned() -> [u8; 32] { hex::decode(APPROVED).unwrap().try_into().unwrap() }

fn route(site: &str, subdir: &str, name: &str, version: &str) -> GitModuleRoute {
    GitModuleRoute::new(PortableHttpsOrigin::parse(site).unwrap(), subdir, name, version).unwrap()
}

fn claims(route: GitModuleRoute, raw: &str, commit: &str, tree: [u8; 32]) -> GitReleaseClaims {
    let tag = route.stable_ref();
    GitReleaseClaims::new(route, &tag, raw, commit, tree).unwrap()
}

fn sample() -> GitReleaseClaims {
    claims(route(SITE, "libs/math", "math", "1.2.3"), &"a".repeat(40), &"b".repeat(40), TREE)
}

fn approved() -> ApprovedGitRelease {
    sample().admit(&IndependentReleasePin::from_fixture(
        route(SITE, "libs/math", "math", "1.2.3"), pinned(),
    ).unwrap()).unwrap()
}

#[test]
fn portable_git_claim_rejects_path_aliases_and_nonexact_ref_shapes() {
    for origin in [
        "file:///C:/some/export", "ssh://example.invalid/team/repo",
        "https://user@example.invalid/team/repo", "https://example.invalid:443/team/repo",
        "https://Example.invalid/team/repo", "https://example.invalid/team/../repo",
        "https://example.invalid/team/repo.git", "https://example.invalid/team/repo?key=x",
        "https://example.invalid/team/repo#section", "https://example.invalid/team/%72epo",
        "https://example.invalid/team/repo/", "https://example.invalid/alias//repo",
        "https://127.0.0.1/team/repo", "https://127.0x1/team/repo",
        "https://example.1invalid/team/repo",
    ] {
        assert_eq!(PortableHttpsOrigin::parse(origin), Err(Refusal::Origin));
    }
    for subdir in ["../shared", "libs\\math", "lib/CON", "libs/math/"] {
        assert_eq!(GitModuleRoute::new(PortableHttpsOrigin::parse(SITE).unwrap(), subdir, "math", "1.2.3"),
            Err(Refusal::Route));
    }
    for version in ["1.2", "01.2.3", "^1.2.3", "1.2.3-alpha", "18446744073709551616.2.3"] {
        assert_eq!(GitModuleRoute::new(PortableHttpsOrigin::parse(SITE).unwrap(), "", "math", version),
            Err(Refusal::Route));
    }
    let root = route(SITE, "", "math", "1.2.3");
    assert!(GitReleaseClaims::new(root.clone(), "refs/tags/v1.2.3", &"d".repeat(64), &"d".repeat(64), TREE).is_ok());
    for (reference, raw, commit) in [
        (TAG, "a".repeat(40), "b".repeat(40)),
        ("refs/heads/v1.2.3", "a".repeat(40), "b".repeat(40)),
        ("refs/tags/v1.2.3", "a".repeat(64), "b".repeat(40)),
        ("refs/tags/v1.2.3", "A".repeat(40), "b".repeat(40)),
        ("refs/tags/v1.2.3", "0".repeat(40), "b".repeat(40)),
    ] {
        assert!(matches!(GitReleaseClaims::new(root.clone(), reference, &raw, &commit, TREE), Err(Refusal::GitIdentity)));
    }
}

#[test]
fn independent_provenance_pin_binds_origin_selector_and_content_without_activation() {
    let allowed = route(SITE, "libs/math", "math", "1.2.3");
    let approval = IndependentReleasePin::from_fixture(allowed.clone(), pinned()).unwrap();
    let release = sample().admit(&approval).unwrap();
    let pin = release.pin();
    assert_eq!(pin.route().origin().as_str(), SITE);
    assert_eq!((pin.route().subdir(), pin.route().module(), pin.route().version()), ("libs/math", "math", "1.2.3"));
    assert_eq!(pin.full_ref(), TAG);
    assert_eq!(pin.raw_tag(), "a".repeat(40).as_str());
    assert_eq!(pin.commit(), "b".repeat(40).as_str());
    assert_eq!(pin.content_digest(), &TREE);
    assert_eq!(pin.release_sha256(), &pinned());
    for changed in [
        claims(route("https://mirror.invalid/team/repo", "libs/math", "math", "1.2.3"), &"a".repeat(40), &"b".repeat(40), TREE),
        claims(route(SITE, "libs/copy", "math", "1.2.3"), &"a".repeat(40), &"b".repeat(40), TREE),
        claims(route(SITE, "libs/math", "copy", "1.2.3"), &"a".repeat(40), &"b".repeat(40), TREE),
        claims(route(SITE, "libs/math", "math", "1.2.4"), &"a".repeat(40), &"b".repeat(40), TREE),
        claims(allowed.clone(), &"c".repeat(40), &"b".repeat(40), TREE),
        claims(allowed.clone(), &"a".repeat(40), &"c".repeat(40), TREE),
        claims(allowed.clone(), &"a".repeat(40), &"b".repeat(40), [0x32; 32]),
    ] {
        assert!(matches!(changed.admit(&approval), Err(Refusal::Approval)));
    }
    let tree_only = IndependentReleasePin::from_fixture(allowed, TREE).unwrap();
    assert!(matches!(sample().admit(&tree_only), Err(Refusal::Approval)));
}

#[test]
fn enable_intent_is_per_project_and_stale_lock_or_policy_refuses() {
    let admitted = approved();
    let allowed = admitted.pin().route();
    let manifest = b"[modules]\nallow=['mathlib']\n";
    let other_manifest = b"[modules]\nallow=[]\n";
    let old_lock = b"existing exact lock bytes\n";
    let request = |alias, exact_route, exact_release_sha256| ExplicitProjectEnable {
        alias, exact_route, exact_release_sha256,
    };
    let plan = ProjectBindingPlan::prepare(
        ProjectLockSnapshot::capture(manifest, Some(old_lock)).unwrap(),
        request("mathlib", allowed, admitted.pin().release_sha256()), &admitted,
    ).unwrap();
    assert_eq!(plan.alias(), "mathlib");
    assert_eq!(plan.pin().content_digest(), &TREE);
    assert_eq!(plan.verify_current(manifest, Some(old_lock)), Ok(()));
    assert_eq!(plan.verify_current(other_manifest, Some(old_lock)), Err(Refusal::StaleProject));
    assert_eq!(plan.verify_current(manifest, Some(b"existing exact lock bytes\r\n")), Err(Refusal::StaleProject));
    assert_eq!(plan.verify_current(manifest, None), Err(Refusal::StaleProject));
    let other = ProjectBindingPlan::prepare(
        ProjectLockSnapshot::capture(other_manifest, None).unwrap(),
        request("numbers", allowed, admitted.pin().release_sha256()), &admitted,
    ).unwrap();
    assert_eq!(other.alias(), "numbers");
    assert_eq!(other.pin(), plan.pin());
    assert_eq!(other.verify_current(other_manifest, Some(b"")), Err(Refusal::StaleProject));
    assert_eq!(other.verify_current(other_manifest, None), Ok(()));
    for alias in ["fs", "minstd", "../math", "math-old"] {
        assert!(matches!(ProjectBindingPlan::prepare(
            ProjectLockSnapshot::capture(manifest, Some(old_lock)).unwrap(),
            request(alias, allowed, admitted.pin().release_sha256()), &admitted,
        ), Err(Refusal::Alias)));
    }
    assert!(matches!(ProjectBindingPlan::prepare(
        ProjectLockSnapshot::capture(manifest, Some(old_lock)).unwrap(),
        request("mathlib", allowed, &[0x31; 32]), &admitted,
    ), Err(Refusal::Approval)));
}

#[test]
fn canonical_activation_alias_is_separate_from_signed_route_and_wire_version() {
    use super::activation_wire::{self, ActivationLockRefusal};
    let admitted = approved();
    let route = admitted.pin().route();
    let manifest = b"[modules]\nallow=['MathLibrary']\n";
    let plan = |alias, contract| ProjectBindingPlan::prepare_with_contract(
        ProjectLockSnapshot::capture(manifest, None).unwrap(),
        ExplicitProjectEnable { alias, exact_route: route, exact_release_sha256: admitted.pin().release_sha256() },
        &admitted, contract);
    let old = plan("mathlib", ConsumerAliasContract::LegacyV5).unwrap();
    let new = plan("MathLibrary", ConsumerAliasContract::CanonicalV6).unwrap();
    let expected_v5 = format!("version = 5\n\n[offline_module]\nalias = \"mathlib\"\norigin = \"{SITE}\"\nsubdir = \"libs/math\"\nmodule = \"math\"\nversion = \"1.2.3\"\nfull_ref = \"{TAG}\"\nraw_tag = \"{}\"\npeeled_commit = \"{}\"\ncontent_id = \"{}\"\nrelease_sha256 = \"{APPROVED}\"\n",
        "a".repeat(40), "b".repeat(40), "31".repeat(32));
    let encoded_old = activation_wire::encode(&old).unwrap();
    assert_eq!(encoded_old, expected_v5);
    assert_eq!(old.pin(), new.pin());
    assert_eq!(old.pin().release_sha256(), &pinned());
    let encoded_new = activation_wire::encode(&new).unwrap();
    assert_eq!(encoded_new, expected_v5.replace("version = 5", "version = 6").replace("alias = \"mathlib\"", "alias = \"MathLibrary\""));
    assert!(activation_wire::decode(encoded_old.as_bytes(), ConsumerAliasContract::LegacyV5).is_ok());
    assert!(activation_wire::decode(encoded_new.as_bytes(), ConsumerAliasContract::CanonicalV6).is_ok());
    assert!(matches!(activation_wire::decode(encoded_new.as_bytes(), ConsumerAliasContract::LegacyV5), Err(ActivationLockRefusal::Format)));
    assert!(matches!(activation_wire::decode(encoded_old.as_bytes(), ConsumerAliasContract::CanonicalV6), Err(ActivationLockRefusal::Format)));
    for bad in ["mathLibrary", "TimerWheel", "Io", "bad-name", "Math_Library", ""] {
        assert!(matches!(plan(bad, ConsumerAliasContract::CanonicalV6), Err(Refusal::Alias)));
    }
    assert!(matches!(plan("MathLibrary", ConsumerAliasContract::LegacyV5), Err(Refusal::Alias)));
    let wrong_pin = ExplicitProjectEnable { alias: "MathLibrary", exact_route: route, exact_release_sha256: &[0x32; 32] };
    assert!(matches!(ProjectBindingPlan::prepare_with_contract(
        ProjectLockSnapshot::capture(manifest,None).unwrap(), wrong_pin, &admitted, ConsumerAliasContract::CanonicalV6
    ),Err(Refusal::Approval)));
    let tampered_alias=encoded_new.replace("MathLibrary", "Mathlibrary");
    assert!(activation_wire::decode(tampered_alias.as_bytes(), ConsumerAliasContract::CanonicalV6).unwrap() != activation_wire::expected_row(&new));
    let tampered_module=encoded_new.replace("module = \"math\"", "module = \"other\"");
    assert!(activation_wire::decode(tampered_module.as_bytes(), ConsumerAliasContract::CanonicalV6).unwrap() != activation_wire::expected_row(&new));
    assert_eq!(new.verify_current(b"[modules]\nallow=['Mathlibrary']\n",None),Err(Refusal::StaleProject));
}

#[test]
fn canonical_activation_exact_row_and_snapshot_refuses_all_tampering() {
    use super::activation_wire::{self, ActivationLockRefusal};
    let admitted = approved();
    let manifest = b"[dependencies]\nMathLibrary = {}\n[modules]\nallow=['MathLibrary']\n";
    let request = || ExplicitProjectEnable {
        alias: "MathLibrary", exact_route: admitted.pin().route(),
        exact_release_sha256: admitted.pin().release_sha256(),
    };
    let create = |lock: Option<&[u8]>| ProjectBindingPlan::prepare_with_contract(
        ProjectLockSnapshot::capture(manifest, lock).unwrap(), request(), &admitted,
        ConsumerAliasContract::CanonicalV6,
    ).unwrap();
    let golden = activation_wire::encode(&create(None)).unwrap();
    let plan = create(Some(golden.as_bytes()));
    assert!(activation_wire::decode(golden.as_bytes(), plan.contract()).unwrap()
        == activation_wire::expected_row(&plan));
    assert_eq!(plan.verify_current(manifest, Some(golden.as_bytes())), Ok(()));
    assert_eq!(plan.verify_current(manifest, None), Err(Refusal::StaleProject));
    // Independent plan and exact held bytes, never bind authority from a
    // decoded field. Even valid-wire alternate coordinates cannot match.
    let fields = [
        ("alias", "MathLibrary".to_owned(), "Mathlibrary".to_owned()),
        ("origin", SITE.to_owned(), "https://mirror.invalid/team/repo".to_owned()),
        ("subdir", "libs/math".to_owned(), "libs/copy".to_owned()),
        ("module", "math".to_owned(), "copy".to_owned()),
        ("version", "1.2.3".to_owned(), "1.2.4".to_owned()),
        ("full_ref", TAG.to_owned(), "refs/tags/libs/copy/v1.2.3".to_owned()),
        ("raw_tag", "a".repeat(40), "c".repeat(40)),
        ("peeled_commit", "b".repeat(40), "d".repeat(40)),
        ("content_id", "31".repeat(32), "32".repeat(32)),
        ("release_sha256", APPROVED.to_owned(), "42".repeat(32)),
    ];
    for (name, old, new) in fields {
        let old = format!("{name} = \"{old}\"");
        let new = format!("{name} = \"{new}\"");
        assert_eq!(golden.matches(&old).count(), 1);
        let tampered = golden.replacen(&old, &new, 1);
        let row = activation_wire::decode(tampered.as_bytes(), plan.contract()).unwrap();
        assert!(row != activation_wire::expected_row(&plan), "accepted changed {name}");
        assert_eq!(plan.verify_current(manifest, Some(tampered.as_bytes())), Err(Refusal::StaleProject));
    }
    for malformed in [
        golden.replacen("version = 6", "version = 7", 1),
        golden.replacen("version = 6", "version = 5", 1),
        golden.replacen("alias = \"MathLibrary\"", "alias = \"mathLibrary\"", 1),
        golden.replacen("alias = \"MathLibrary\"", "alias = \"TimerWheel\"", 1),
        golden.replacen("alias = \"MathLibrary\"", "alias = \"Io\"", 1),
        format!("{golden}unexpected = \"extra\"\n"),
        format!("{golden}alias = \"Other\"\n"),
    ] {
        assert!(matches!(activation_wire::decode(malformed.as_bytes(), plan.contract()),
            Err(ActivationLockRefusal::Format)));
    }
    // Opening under the current alias cannot reinterpret an existing v5
    // projection. Legacy wire bytes remain admitted exactly with v5.
    let legacy = ProjectBindingPlan::prepare(
        ProjectLockSnapshot::capture(b"[modules]\nallow=['mathlib']\n", None).unwrap(),
        ExplicitProjectEnable { alias: "mathlib", exact_route: admitted.pin().route(),
            exact_release_sha256: admitted.pin().release_sha256() }, &admitted,
    ).unwrap();
    let old = activation_wire::encode(&legacy).unwrap();
    assert!(activation_wire::decode(old.as_bytes(), legacy.contract()).unwrap()
        == activation_wire::expected_row(&legacy));
    assert!(matches!(activation_wire::decode(old.as_bytes(), plan.contract()), Err(ActivationLockRefusal::Format)));
    assert!(matches!(activation_wire::decode(golden.as_bytes(), legacy.contract()), Err(ActivationLockRefusal::Format)));
    assert_eq!(plan.pin(), legacy.pin());
    assert_eq!(plan.verify_current(b"[dependencies]\nMathlibrary = {}\n[modules]\nallow=['Mathlibrary']\n",
        Some(golden.as_bytes())), Err(Refusal::StaleProject));
}
