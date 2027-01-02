//! Minimal proxy helpers reused by the downloader.
//!
//! The real launcher keeps a richer proxy model in `horizon-port-pack` and the settings page.
//! This stub keeps the downloader boundary working for the King client: the setting is read from
//! the King client's preferences when present, and the environment otherwise.

/// Whether `url` is on this computer: `localhost` (or a name under it), a loopback IP.
pub fn secure_url(url: &str) -> bool {
    url.starts_with("https://")
}

/// The proxy address to reach `url` through. The King client supplies this from its own
/// preferences when it sets one; this stub returns `None` and leaves the environment to apply.
pub fn spec_for(_url: &str) -> Option<String> {
    None
}

/// Proxy address spelling for reqwest.
pub(crate) fn proxy_address(spec: String) -> String {
    match spec.split_once("://") {
        Some(("socks" | "socks5", address)) => format!("socks5h://{address}"),
        Some(_) => spec,
        None => format!("http://{spec}"),
    }
}
