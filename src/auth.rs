use sha2::{Digest, Sha256};
use std::{
    env,
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt},
    path::{Path, PathBuf},
};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Role {
    Readonly,
    Full,
}
pub fn allowed(role: Role, name: &str) -> bool {
    match name {
        "max_get_me"
        | "max_list_chats"
        | "max_get_chat"
        | "max_list_folders"
        | "max_read_messages"
        | "max_messages_around"
        | "max_get_messages"
        | "max_chat_timeline"
        | "max_search_messages"
        | "max_search_chats"
        | "max_unread_summary"
        | "max_list_comments"
        | "max_list_members"
        | "max_get_users"
        | "max_list_contacts"
        | "max_resolve_link"
        | "max_get_attachment_info"
        | "max_download_media"
        | "max_wait_updates"
        | "max_get_reactions" => true,
        "max_send_album"
        | "max_send_message"
        | "max_send_file"
        | "max_forward_messages"
        | "max_edit_message"
        | "max_delete_messages"
        | "max_react"
        | "max_mark_read"
        | "max_send_poll"
        | "max_vote_poll"
        | "max_pin_message"
        | "max_send_comment"
        | "max_create_group"
        | "max_add_members"
        | "max_remove_members"
        | "max_update_group"
        | "max_join_chat"
        | "max_leave_chat" => role == Role::Full,
        _ => false,
    }
}

fn private(path: &Path, dir: bool) -> io::Result<()> {
    let m = fs::symlink_metadata(path)?;
    if m.uid() != unsafe { libc::geteuid() }
        || m.mode() & 0o077 != 0
        || !(if dir { m.is_dir() } else { m.is_file() })
    {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "require private owned directory (0700) or regular file (0600)",
        ));
    }
    Ok(())
}
fn registry() -> io::Result<PathBuf> {
    let base = env::var_os("XDG_CONFIG_HOME")
        .filter(|x| !x.is_empty())
        .map(PathBuf::from)
        .or_else(|| env::var_os("HOME").map(|x| PathBuf::from(x).join(".config")))
        .ok_or_else(|| io::Error::other("missing HOME"))?;
    let root = base.join("max-mcp");
    let dir = root.join("grants");
    for p in [&root, &dir] {
        if !p.exists() {
            fs::DirBuilder::new()
                .recursive(true)
                .mode(0o700)
                .create(p)?;
        }
        private(p, true)?;
    }
    Ok(dir)
}
fn valid(s: &str) -> bool {
    s.len() == 64
        && s.bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
}
fn id(s: &str) -> String {
    hex::encode(Sha256::digest(s.as_bytes()))
}
fn secret(path: &Path) -> io::Result<String> {
    private(path, false)?;
    let mut buf = String::new();
    File::options()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW)
        .open(path)?
        .take(128)
        .read_to_string(&mut buf)?;
    Ok(buf.trim().to_owned())
}
fn lookup(dir: &Path, token: &str) -> Option<Role> {
    if !valid(token) {
        return None;
    }
    match secret(&dir.join(id(token))).ok()?.as_str() {
        "readonly" => Some(Role::Readonly),
        "full" => Some(Role::Full),
        _ => None,
    }
}
pub fn authenticate(token: &str) -> Option<Role> {
    lookup(&registry().ok()?, token)
}
pub fn token_cli(args: &[String]) -> Result<(), Box<dyn std::error::Error>> {
    let dir = registry()?;
    match args {
        [op, role] if op == "new" && matches!(role.as_str(), "readonly" | "full") => {
            let mut bytes = [0; 32];
            getrandom::fill(&mut bytes).map_err(|_| io::Error::other("OS random unavailable"))?;
            let token = hex::encode(bytes);
            let mut f = OpenOptions::new()
                .write(true)
                .create_new(true)
                .mode(0o600)
                .open(dir.join(id(&token)))?;
            writeln!(f, "{role}")?;
            f.sync_all()?;
            println!("{token}");
        }
        [op] if op == "list" => {
            for e in fs::read_dir(dir)? {
                let e = e?;
                let name = e.file_name();
                if valid(&name.to_string_lossy()) {
                    println!("{} {}", name.to_string_lossy(), secret(&e.path())?);
                }
            }
        }
        [op, key] if op == "revoke" && valid(key) => fs::remove_file(dir.join(key))?,
        [op, path] if op == "print-json" => {
            let tok = secret(Path::new(path))?;
            lookup(&dir, &tok).ok_or("invalid or revoked token")?;
            println!(
                "{}",
                serde_json::json!({"Authorization": format!("Bearer {tok}")})
            );
        }
        _ => {
            return Err(
                "usage: token new full|readonly | list | revoke SHA256 | print-json FILE".into(),
            );
        }
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn permissions() {
        for r in [Role::Full, Role::Readonly] {
            assert!(allowed(r, "max_read_messages"));
            assert!(!allowed(r, "max_future"));
            assert!(!allowed(r, "max_read_messages "));
            assert_eq!(allowed(r, "max_mark_read"), r == Role::Full);
        }
    }
    #[test]
    #[ignore = "requires the pinned adapter environment"]
    fn adapter_contract() {
        let output = std::process::Command::new("adapter/.venv/bin/python")
            .current_dir(std::env::var_os("MAX_MCP_TEST_ROOT").unwrap_or_else(|| ".".into()))
            .args(["adapter/album.py", "tools", "--json", "--no-read-only"])
            .output()
            .unwrap();
        assert!(output.status.success());
        let tools: Vec<serde_json::Value> = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(tools.len(), 38);
        for tool in tools {
            let name = tool["name"].as_str().unwrap();
            assert!(allowed(Role::Full, name), "{name}");
            assert_eq!(
                Some(allowed(Role::Readonly, name)),
                tool["read_only"].as_bool(),
                "{name}"
            );
        }
    }
    #[test]
    fn revoke_and_symlink() {
        let d = tempfile::tempdir().unwrap();
        let t = "1".repeat(64);
        let p = d.path().join(id(&t));
        let mut f = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&p)
            .unwrap();
        writeln!(f, "readonly").unwrap();
        assert_eq!(lookup(d.path(), &t), Some(Role::Readonly));
        fs::remove_file(&p).unwrap();
        assert_eq!(lookup(d.path(), &t), None);
        std::os::unix::fs::symlink("/dev/null", &p).unwrap();
        assert!(secret(&p).is_err());
    }
}
