//! The project identity (#97): the `origin` remote, normalized. On the network
//! the instances send only a hash of it.

use std::path::Path;

use sha2::{Digest, Sha256};

/// Normalize a remote URL to `<host>/<owner>/<repo>` in lower case. The
/// protocol, the user, the port and the `.git` suffix go away. Thus
/// `git@github.com:Owner/Game.git` and `https://github.com/owner/game` give
/// the same identity. Returns `None` for a value that has no host and path.
pub fn normalize_remote_url(url: &str) -> Option<String> {
    let mut rest = url.trim().to_string();
    if rest.is_empty() {
        return None;
    }
    let scp_like = !rest.contains("://");
    if let Some((_, tail)) = rest.split_once("://") {
        rest = tail.to_string();
    }
    // The user part: `git@host...` or `user:token@host/...`.
    if let Some(at) = rest.find('@') {
        let slash = rest.find('/').unwrap_or(rest.len());
        if at < slash {
            rest = rest[at + 1..].to_string();
        }
    }
    let (host, path) = if scp_like {
        // `host:owner/repo`
        let (host, path) = rest.split_once(':')?;
        (host.to_string(), path.to_string())
    } else {
        let (host, path) = rest.split_once('/')?;
        // Remove the port.
        let host = host.split(':').next().unwrap_or(host).to_string();
        (host, path.to_string())
    };
    let path = path
        .trim_matches('/')
        .trim_end_matches(".git")
        .trim_matches('/')
        .to_string();
    let host = host.trim().to_lowercase();
    if host.is_empty() || path.is_empty() {
        return None;
    }
    Some(format!("{host}/{}", path.to_lowercase()))
}

/// The identity of the project at `root`: the normalized `origin` URL.
pub fn project_identity(root: &Path) -> Option<String> {
    let url = super::git::text(root, &["remote", "get-url", "origin"])?;
    normalize_remote_url(&url)
}

/// The value that goes on the network: the hex SHA-256 of a fixed prefix and
/// the identity.
pub fn project_hash(identity: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(b"lmbrain-lite-project:");
    hasher.update(identity.as_bytes());
    hasher
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remotes_with_the_same_repository_give_one_identity() {
        let expected = Some("github.com/owner/game".to_string());
        for url in [
            "git@github.com:Owner/Game.git",
            "https://github.com/owner/game",
            "https://github.com/Owner/Game.git/",
            "ssh://git@github.com:22/owner/game.git",
            "https://user:token@github.com/owner/game.git",
        ] {
            assert_eq!(normalize_remote_url(url), expected, "{url}");
        }
        assert_eq!(normalize_remote_url(""), None);
        assert_eq!(normalize_remote_url("github.com"), None);
    }

    #[test]
    fn the_hash_hides_the_url() {
        let hash = project_hash("github.com/owner/game");
        assert_eq!(hash.len(), 64);
        assert!(!hash.contains("game"));
        assert_eq!(hash, project_hash("github.com/owner/game"));
        assert_ne!(hash, project_hash("github.com/owner/other"));
    }
}
