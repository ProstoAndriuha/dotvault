use dotvault::vault::{
    add_file, apply_profile, diff_entries, init_vault, status, switch_profile, EntryState,
    VaultPaths,
};
use tempfile::tempdir;

#[test]
fn full_encrypted_profile_lifecycle_and_redacted_diff() {
    let dir = tempdir().unwrap();
    let home = dir.path().join("home");
    let vault_dir = dir.path().join("vault");
    let key_path = dir.path().join("keys/key.txt");
    std::fs::create_dir_all(home.join(".cursor")).unwrap();

    let paths = VaultPaths {
        vault_dir: vault_dir.clone(),
        key_path,
        home_dir: Some(home.clone()),
    };

    // 1. Initialize vault
    let recipient = init_vault(&paths, "work").unwrap();
    assert!(recipient.starts_with("age1"));

    // 2. Create a secret MCP config and track it (encrypted by default)
    let mcp_path = home.join(".cursor/mcp.json");
    let original_secret = "{\"api_key\":\"sk-work-super-secret-12345\",\"env\":\"work\"}\n";
    std::fs::write(&mcp_path, original_secret).unwrap();

    let entry = add_file(&paths, &mcp_path, None, false).unwrap();
    assert!(entry.encrypted);
    assert_eq!(entry.target, "~/.cursor/mcp.json");

    // 3. Verify stored ciphertext in vault does NOT contain plaintext secret!
    let vault_blob = std::fs::read(vault_dir.join(&entry.vault_rel)).unwrap();
    let blob_lossy = String::from_utf8_lossy(&vault_blob);
    assert!(!blob_lossy.contains("sk-work-super-secret-12345"));

    // 4. Status is clean
    let (active, items) = status(&paths).unwrap();
    assert_eq!(active, "work");
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].state, EntryState::Clean);

    // 5. Modify local file -> status becomes modified, redacted diff hides secret
    std::fs::write(
        &mcp_path,
        "{\"api_key\":\"sk-work-changed-99999\",\"env\":\"staging\"}\n",
    )
    .unwrap();
    let (_, items2) = status(&paths).unwrap();
    assert_eq!(items2[0].state, EntryState::Modified);

    let diffs = diff_entries(&paths, None, true).unwrap();
    assert_eq!(diffs.len(), 1);
    assert!(!diffs[0].1.contains("sk-work-super-secret-12345"));
    assert!(!diffs[0].1.contains("sk-work-changed-99999"));

    // 6. Switch to `personal` profile with a different secret, then switch back to `work` and apply!
    switch_profile(&paths, "personal").unwrap();
    let personal_secret = "{\"api_key\":\"sk-personal-77777\",\"env\":\"personal\"}\n";
    std::fs::write(&mcp_path, personal_secret).unwrap();
    add_file(&paths, &mcp_path, Some("personal"), false).unwrap();

    switch_profile(&paths, "work").unwrap();
    let applied = apply_profile(&paths, false, false).unwrap();
    assert_eq!(applied, vec!["~/.cursor/mcp.json"]);
    assert_eq!(std::fs::read_to_string(&mcp_path).unwrap(), original_secret);
}
