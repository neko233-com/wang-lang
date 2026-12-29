use super::*;
use super::super::{GitReleaseClaims, IndependentReleasePin};
use crate::manifest::store::{ModuleTreeEntry, ModuleTreeManifest};

const ORIGIN: &str = "https://example.org/studio/modules";
const EMPTY_EDGES: &[u8] = b"version = 2\n";
const SOURCE: &[u8] = b"pub fn Answer() -> int32 { return 42; }\n";

fn indexed_package(manifest: &[u8]) -> ModuleTreeManifest {
    let row = |path: &str, bytes: &[u8]| ModuleTreeEntry {
        path: path.into(), len: bytes.len() as u64, sha256: Sha256::digest(bytes).into(),
    };
    ModuleTreeManifest::from_ordered(vec![row("src/Main.wang", SOURCE), row("wang.toml", manifest)]).unwrap()
}

fn fixture_manifest(name: &str, version: &str, ranges: &[u8]) -> String {
    let section = "[package.metadata.wang_resolve";
    let ranges = std::str::from_utf8(ranges).unwrap().replace("[dependencies.", &format!("{section}.dependencies."));
    format!("[package]\nname='{name}'\nversion='{version}'\nentry='src/Main.wang'\n\n{section}]\n{ranges}")
}

fn edge(text: &mut String, alias: &str, subdir: &str, name: &str, requirement: &str) {
    use std::fmt::Write;
    write!(text, "\n[dependencies.{alias}]\norigin = '{ORIGIN}'\nsubdir = '{subdir}'\nmodule = '{name}'\nrequirement = '{requirement}'\n").unwrap();
}

fn row(
    subdir: &str, name: &str, version: &str, tag_digit: char, edges: &[u8],
) -> (ModuleKey, Candidate) {
    let route = GitModuleRoute::new(PortableHttpsOrigin::parse(ORIGIN).unwrap(),
        subdir, name, version).unwrap();
    let raw_tag: String = std::iter::repeat_n(tag_digit, 40).collect();
    let commit = "a".repeat(40);
    let manifest = fixture_manifest(name, version, edges);
    let indexed = indexed_package(manifest.as_bytes());
    let content = indexed.content_id();
    let claims = GitReleaseClaims::new(route.clone(), &route.stable_ref(), &raw_tag, &commit, *content.as_bytes()).unwrap();
    let expected = IndependentReleasePin::from_fixture(route, claims.transcript_sha256()).unwrap();
    let approved = claims.admit(&expected).unwrap();
    assert!(admit_member(approved.pin(), &[9; 32], manifest.as_bytes()).is_err());
    let older = fixture_manifest(name, "0.0.0", edges);
    assert!(admit_member(approved.pin(), content.as_bytes(), older.as_bytes()).is_err());
    let no_marker = format!("[package]\nname='{name}'\nversion='{version}'\n");
    assert!(admit_member(approved.pin(), content.as_bytes(), no_marker.as_bytes()).is_err());
    admit_member(approved.pin(), content.as_bytes(), manifest.as_bytes()).unwrap()
}

#[test]
fn authenticated_ranges_backtrack_and_explain_diamond_without_moving_a_pin() {
    let leaf = fixture_manifest("tiny", "1.0.0", EMPTY_EDGES);
    let index = indexed_package(leaf.as_bytes());
    assert_eq!(ModuleTreeManifest::parse_header(index.canonical_bytes()).unwrap().content_id(), index.content_id());
    #[cfg(all(windows, target_arch = "x86_64", target_env = "msvc"))]
    crate::manifest::store::assert_range_index_selects_only_manifest(&index, leaf.as_bytes());

    let mut root = "version = 2\n".to_string();
    edge(&mut root, "Alpha", "", "alpha", "^1.0.0");
    edge(&mut root, "Beta", "lib/beta", "beta", "^1.0.0");
    let mut low = "version = 2\n".to_string();
    edge(&mut low, "Low", "lib/common", "common", "^1.0.0");
    let mut high = "version = 2\n".to_string();
    edge(&mut high, "High", "lib/common", "common", "^2.0.0");
    let mut right = "version = 2\n".to_string();
    edge(&mut right, "Right", "lib/common", "common", ">=1.4.0, <2.0.0");
    let rows = [
        row("", "alpha", "1.2.0", '1', high.as_bytes()),
        row("lib/beta", "beta", "1.0.0", '2', right.as_bytes()),
        row("lib/common", "common", "2.0.0", '3', EMPTY_EDGES),
        row("", "alpha", "1.1.0", '4', low.as_bytes()),
        row("lib/common", "common", "1.5.0", '5', EMPTY_EDGES),
    ];
    let build_catalog = |rows: Vec<(ModuleKey, Candidate)>| {
        let mut catalog = CandidateCatalog::new();
        for (key, candidate) in rows { catalog.entry(key).or_default().push(candidate); }
        catalog
    };
    let normal = build_catalog(rows.to_vec());
    let reversed = build_catalog(rows.iter().cloned().rev().collect());
    let planned = solve(root.as_bytes(), &normal, None, false).unwrap();
    assert_eq!(planned, solve(root.as_bytes(), &reversed, None, false).unwrap());
    assert_eq!(planned.selected.len(), 3);
    let (alpha, common) = (ModuleKey::new(ORIGIN, "", "alpha").unwrap(),
        ModuleKey::new(ORIGIN, "lib/common", "common").unwrap());
    assert_eq!(planned.selected[&alpha].release().route().version(), "1.1.0");
    assert_eq!(planned.selected[&common].release().route().version(), "1.5.0");

    let mut conflict = normal;
    conflict.get_mut(&alpha).unwrap().retain(|c| c.version.to_string() == "1.2.0");
    let message = solve(root.as_bytes(), &conflict, None, false).unwrap_err();
    for witness in ["-> Alpha", "-> High", "^2.0.0", "-> Beta", "-> Right", ">=1.4.0,<2.0.0"] {
        assert!(message.contains(witness), "{message}");
    }
    let mut moved = reversed;
    let (_, changed) = row("lib/common", "common", "1.5.0", '6', EMPTY_EDGES);
    let incumbent = moved.get_mut(&common).unwrap().iter_mut().find(|c| c.version == changed.version).unwrap();
    assert_eq!(incumbent.release.commit(), changed.release.commit());
    *incumbent = changed;
    for update in [false, true] {
        let error = solve(root.as_bytes(), &moved, Some(&planned), update).unwrap_err();
        assert!(error.contains("moved or changed proof"), "{error}");
    }
    assert_eq!(planned.selected[&common].release().raw_tag(), "5".repeat(40));
    // A missing approved input is not a compatibility failure and must
    // not change the prior selection or silently skip dependency edges.
    moved.remove(&common);
    assert!(solve(root.as_bytes(), &moved, None, false).unwrap_err().contains("snapshot is incomplete"));
    assert!("^0.2.3".parse::<solver::Requirement>().unwrap().matches("0.2.9".parse().unwrap()));
    assert!(!"^0.2.3".parse::<solver::Requirement>().unwrap().matches("0.3.0".parse().unwrap()));
    assert!("1.2.3-rc.1".parse::<solver::Requirement>().is_err());
}

fn capsule_row(out: &mut String, candidate: &Candidate) {
    use std::fmt::Write;
    let release = &candidate.release;
    let route = release.route();
    write!(out, "\n[[candidates]]\norigin='{}'\nsubdir='{}'\nmodule='{}'\nversion='{}'\n\
        raw_tag='{}'\npeeled_commit='{}'\ncontent_id='{}'\nrelease_sha256='{}'\n",
        route.origin().as_str(), route.subdir(), route.module(), route.version(),
        release.raw_tag(), release.commit(), hex::encode(release.content_digest()),
        hex::encode(release.release_sha256())).unwrap();
}

#[test]
fn capsule_and_response_bind_all_candidates_without_issuing_authority() {
    use super::preview::{PreviewIntent, MAX_RESOLVE_CAPSULE_BYTES};
    let (key, low) = row("lib/common", "common", "1.0.0", '1', EMPTY_EDGES);
    let (_, high) = row("lib/common", "common", "1.2.0", '2', EMPTY_EDGES);
    let mut root = "version = 2\n".to_string();
    edge(&mut root, "Primary", "lib/common", "common", "^1.0.0");
    edge(&mut root, "Shared", "lib/common", "common", ">=1.0.0, <2.0.0");
    let caps = |root: &str, rows: &[&Candidate]| {
        let mut text = root.to_owned();
        for candidate in rows { capsule_row(&mut text, candidate); }
        text
    };
    let a = caps(&root, &[&low, &high]);
    let mut reordered = "version = 2\n".to_string();
    edge(&mut reordered, "Shared", "lib/common", "common", ">=1.0.0,<2.0.0");
    edge(&mut reordered, "Primary", "lib/common", "common", "^1.0.0");
    let b = caps(&reordered, &[&high, &low]);
    let (scope_a, proposed) = PreviewIntent::parse(a.as_bytes()).unwrap().into_parts();
    let (scope_b, reversed) = PreviewIntent::parse(b.as_bytes()).unwrap().into_parts();
    assert_eq!(proposed.iter().map(|i| i.route.version()).collect::<Vec<_>>(), ["1.0.0", "1.2.0"]);
    for (left, right) in proposed.iter().zip(&reversed) {
        assert_eq!(left.route, right.route);
        assert_eq!(left.content_id, right.content_id);
        assert_eq!(left.claims.transcript_sha256(), right.claims.transcript_sha256());
    }

    // Actual pure solve uses the separately fixture-approved candidate
    // pins, never either parsed untrusted CapsuleIntent's claims.
    let approved = CandidateCatalog::from([(key.clone(), vec![low.clone(), high.clone()])]);
    let solved = solve_parsed(root.as_bytes(), &scope_a.roots, &approved, None, false).unwrap();
    let first = scope_a.encode_response(&solved).unwrap();
    let same = scope_b.encode_response(&solved).unwrap();
    assert_eq!(first, same);
    // Independently authored V2 requirement digest and exact response bytes.
    // The release snapshot remains the same /1 domain over signed transcripts.
    let requirements = "39c0447a419c3a38e4d42468f8f036a32fc9e724930d5cdb16124b212b4636e9";
    assert_eq!(hex::encode(solved.requirements_sha256), requirements);
    let mut snapshot = Sha256::new();
    snapshot.update(b"wang-offline-range-release-snapshot/1\0");
    snapshot.update(2u32.to_be_bytes());
    let mut transcripts = [*low.release.release_sha256(), *high.release.release_sha256()];
    transcripts.sort_unstable();
    for value in transcripts { snapshot.update(value); }
    let expected = format!(concat!(
        "{{\"format\":\"wang-offline-range-preview/2\",\"scope\":\"explicit-approved-installed-snapshot\",",
        "\"applied\":false,\"writes\":false,\"requirements_sha256\":\"{}\",\"snapshot_sha256\":\"{}\",",
        "\"admitted_candidates\":2,\"selections\":[{{\"origin\":\"https://example.org/studio/modules\",",
        "\"subdir\":\"lib/common\",\"module\":\"common\",\"version\":\"1.2.0\",",
        "\"full_ref\":\"refs/tags/lib/common/v1.2.0\",\"raw_tag\":\"{}\",\"peeled_commit\":\"{}\",",
        "\"content_id\":\"{}\",\"release_sha256\":\"{}\",\"package_manifest_sha256\":\"{}\",",
        "\"authored_range_version\":2}}]}}\n"),
        requirements, hex::encode(snapshot.finalize()), "2".repeat(40), "a".repeat(40),
        hex::encode(high.release.content_digest()), hex::encode(high.release.release_sha256()),
        hex::encode(high.manifest_sha256));
    assert_eq!(first, expected.as_bytes());
    assert!(first.ends_with(b"\n"));
    let receipt: serde_json::Value = serde_json::from_slice(&first).unwrap();
    assert_eq!(receipt["format"], "wang-offline-range-preview/2");
    assert_eq!(receipt["scope"], "explicit-approved-installed-snapshot");
    assert_eq!(receipt["applied"], false);
    assert_eq!(receipt["writes"], false);
    assert_eq!(receipt["admitted_candidates"], 2);
    assert!(receipt.get("lock").is_none() && receipt.get("receipt").is_none());
    let chosen = receipt["selections"].as_array().unwrap();
    assert_eq!(chosen.len(), 1);
    assert_eq!(chosen[0]["version"], "1.2.0");
    assert_eq!(chosen[0]["authored_range_version"], 2);
    assert_eq!(chosen[0]["release_sha256"], hex::encode(high.release.release_sha256()));

    let wrong_catalog = CandidateCatalog::from([(key, vec![high.clone()])]);
    let smaller = solve_parsed(root.as_bytes(), &scope_a.roots, &wrong_catalog, None, false).unwrap();
    assert_eq!(smaller.selected, solved.selected); // Same winner still isn't the same vetted snapshot.
    assert!(scope_a.encode_response(&smaller).is_err());
    let altered_root = root.replace("^1.0.0", ">=1.1.0");
    let (changed, _) = PreviewIntent::parse(caps(&altered_root, &[&low, &high]).as_bytes()).unwrap().into_parts();
    assert!(changed.encode_response(&solved).is_err());

    assert!(PreviewIntent::parse(caps(&root, &[&low, &low]).as_bytes()).is_err());
    assert!(PreviewIntent::parse(caps(&root, &[&low; 9]).as_bytes()).is_err());
    assert!(PreviewIntent::parse(&vec![b'x'; MAX_RESOLVE_CAPSULE_BYTES + 1]).is_err());
    assert!(PreviewIntent::parse(a.replacen("version = 2\n", "version = 2\nupdate=true\n", 1).as_bytes()).is_err());
    assert!(PreviewIntent::parse(a.replace("^1.0.0", "1.0.0-rc.1").as_bytes()).is_err());
    assert!(PreviewIntent::parse(a.replacen(&"1".repeat(40), &"3".repeat(40), 1).as_bytes()).is_err());
}

#[test]
fn canonical_range_v2_refuses_old_artifacts_without_reinterpreting_signed_pin() {
    use super::preview::PreviewIntent;
    // A real independently indexed legacy authored manifest and exact
    // release transcript remain immutable inputs. No normal V2 admission
    // or export can reinterpret its alias/version under a new contract.
    let old_manifest = fixture_manifest("common", "1.2.0", b"version = 1\n");
    let old_tree = indexed_package(old_manifest.as_bytes()).content_id();
    let route = GitModuleRoute::new(PortableHttpsOrigin::parse(ORIGIN).unwrap(),
        "lib/common", "common", "1.2.0").unwrap();
    let claims = GitReleaseClaims::new(route.clone(), &route.stable_ref(),
        &"2".repeat(40), &"a".repeat(40), *old_tree.as_bytes()).unwrap();
    let approved = IndependentReleasePin::from_fixture(route.clone(), claims.transcript_sha256()).unwrap();
    let old_pin = claims.admit(&approved).unwrap();
    assert!(admit_member(old_pin.pin(), old_tree.as_bytes(), old_manifest.as_bytes()).is_err());
    assert!(validate_authored_range_manifest(old_manifest.as_bytes()).is_err());
    assert!(require_ordinary_leaf_without_range_metadata(old_manifest.as_bytes()).is_err());
    let new_manifest = fixture_manifest("common", "1.2.0", EMPTY_EDGES);
    let new_tree = indexed_package(new_manifest.as_bytes()).content_id();
    assert_ne!(old_tree, new_tree);
    // Even the same unchanged distribution coordinates are NOT a new
    // signed artifact or authority to migrate the old content.
    assert!(admit_member(old_pin.pin(), new_tree.as_bytes(), new_manifest.as_bytes()).is_err());
    let (key, candidate) = row("lib/common", "common", "1.2.0", '2', EMPTY_EDGES);
    assert_eq!(candidate.release.route(), &route);
    assert_ne!(candidate.release.release_sha256(), old_pin.pin().release_sha256());
    let catalog = CandidateCatalog::from([(key.clone(), vec![candidate.clone()])]);
    let mut root = "version = 2\n".to_string();
    edge(&mut root, "Primary", "lib/common", "common", "^1.0.0");
    let plan = solve(root.as_bytes(), &catalog, None, false).unwrap();
    let changed = root.replace("dependencies.Primary", "dependencies.PrimaryAlias");
    let other = solve(changed.as_bytes(), &catalog, None, false).unwrap();
    assert_eq!(plan.selected, other.selected);
    assert_ne!(plan.requirements_sha256, other.requirements_sha256);
    let mut cap = root.clone(); capsule_row(&mut cap, &candidate);
    let (scope, _) = PreviewIntent::parse(cap.as_bytes()).unwrap().into_parts();
    assert!(scope.encode_response(&plan).is_ok());
    assert!(scope.encode_response(&other).is_err());
    for bad in [
        root.replace("version = 2", "version = 1"),
        root.replace("version = 2", "version = 3"),
        root.replace("Primary", "primary"),
        root.replace("Primary", "TimerWheel"),
        root.replace("Primary", "Io"),
    ] {
        assert!(solve(bad.as_bytes(), &catalog, None, false).is_err());
        let mut cap = bad; capsule_row(&mut cap, &candidate);
        assert!(PreviewIntent::parse(cap.as_bytes()).is_err());
    }
    let mut collision = root.clone();
    edge(&mut collision, "PRIMARY", "lib/common", "common", "^1.0.0");
    assert!(solve(collision.as_bytes(), &catalog, None, false).is_err());
    let invalid_manifest = fixture_manifest("common", "1.2.0", collision.as_bytes());
    assert!(validate_authored_range_manifest(invalid_manifest.as_bytes()).is_err());
    // Solver has an independent owner-map guard even if a caller were to
    // create a malformed in-memory catalog rather than admitted source.
    let mut forged = candidate.clone();
    let edge = Edge { target: key.clone(), requirement: "^1.0.0".parse().unwrap() };
    forged.dependencies.insert("SelfAlias".into(), edge.clone());
    forged.dependencies.insert("SELFALIAS".into(), edge);
    let forged_catalog = CandidateCatalog::from([(key, vec![forged])]);
    assert!(solve(root.as_bytes(), &forged_catalog, None, false).is_err());
}
