use wang_core::manifest::{ModulePolicy, ModuleProfile};

fn demo_policy() -> ModulePolicy {
    ModulePolicy {
        allow: vec!["Math".to_string(), "Net".to_string(), "Json".to_string()],
        deny: vec!["package:FileSystem".to_string()],
        profiles: [(
            "server".to_string(),
            ModuleProfile {
                allow: vec![
                    "Math".to_string(),
                    "Net".to_string(),
                    "package:Sync".to_string(),
                    "Io".to_string(),
                ],
                deny: Vec::new(),
            },
        )]
        .into_iter()
        .collect(),
    }
}

#[test]
fn base_profile_allow_deny_and_unset() {
    let policy = demo_policy();
    assert!(policy.is_allowed("Math", None));
    assert!(policy.is_allowed("Net", None));
    assert!(policy.is_allowed("Json", None));
    // Explicit deny wins.
    assert!(!policy.is_allowed("package:FileSystem", None));
    // Anything not listed in allow is disabled.
    assert!(!policy.is_allowed("package:Sync", None));
    assert!(!policy.is_allowed("Unknown", None));
}

#[test]
fn named_profile_replaces_allow_and_unions_deny() {
    let policy = demo_policy();
    assert!(policy.is_allowed("Math", Some("server")));
    assert!(policy.is_allowed("Net", Some("server")));
    assert!(policy.is_allowed("package:Sync", Some("server")));
    assert!(policy.is_allowed("Io", Some("server")));
    // Server profile does not re-list Json, so it drops out of the allow set.
    assert!(!policy.is_allowed("Json", Some("server")));
    // Base deny still applies under the profile.
    assert!(!policy.is_allowed("package:FileSystem", Some("server")));
}

#[test]
fn unknown_profile_falls_back_to_base() {
    let policy = demo_policy();
    assert!(policy.is_allowed("Json", Some("web")));
    assert!(!policy.is_allowed("package:FileSystem", Some("web")));
}

#[test]
fn empty_policy_is_open_default() {
    let policy = ModulePolicy::default();
    assert!(policy.is_default());
    assert!(policy.is_allowed("Anything", None));
    assert!(policy.is_allowed("package:FileSystem", None));
    assert!(!policy.is_allowed("anything", None));
    assert!(!policy.is_allowed("fs", None));
}

#[test]
fn effective_deny_unions_base_and_profile() {
    let policy = demo_policy();
    let base = policy.effective_deny(None);
    assert!(base.contains("package:FileSystem"));
    assert!(!base.contains("package:Sync"));
    let server = policy.effective_deny(Some("server"));
    assert!(server.contains("package:FileSystem"));
    // The base deny stays active under the profile.
    assert!(server.contains("package:FileSystem"));
}

#[test]
fn deny_beats_allow_within_same_list() {
    let policy = ModulePolicy {
        allow: vec!["Net".to_string(), "package:FileSystem".to_string()],
        deny: vec!["package:FileSystem".to_string()],
        profiles: Default::default(),
    };
    assert!(!policy.is_allowed("package:FileSystem", None));
    assert!(policy.is_allowed("Net", None));
}
