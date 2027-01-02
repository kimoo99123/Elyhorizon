use reqwest::{Client, Proxy, redirect, Url};

#[derive(Clone, Debug)]
pub struct Config {
    pub files: usize,
    pub connections: usize,
    pub per_host: usize,
    pub segments: usize,
    pub threshold: u64,
    pub minimum_segment: u64,
    pub connect_timeout: std::time::Duration,
    pub read_timeout: std::time::Duration,
    pub retries: u32,
    pub buffer: usize,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            files: 16,
            connections: 32,
            per_host: 16,
            segments: 8,
            threshold: 32 << 20,
            minimum_segment: 4 << 20,
            connect_timeout: std::time::Duration::from_secs(10),
            read_timeout: std::time::Duration::from_secs(30),
            retries: 5,
            buffer: 128 << 10,
        }
    }
}

impl Config {
    pub fn from_env() -> Self {
        let mut c = Self::default();
        macro_rules! setting {
            ($field:ident,$name:literal) => {
                if let Ok(s) = std::env::var(concat!("HORIZON_DOWNLOAD_", $name)) {
                    if let Ok(n) = s.parse() {
                        c.$field = n;
                    }
                }
            };
        }
        setting!(files, "FILES");
        setting!(connections, "CONNECTIONS");
        setting!(per_host, "PER_HOST");
        setting!(segments, "SEGMENTS");
        setting!(threshold, "THRESHOLD");
        setting!(minimum_segment, "MINIMUM_SEGMENT");
        setting!(retries, "RETRIES");
        setting!(buffer, "BUFFER");
        for (name, value) in [
            ("CONNECT_TIMEOUT", &mut c.connect_timeout),
            ("READ_TIMEOUT", &mut c.read_timeout),
        ] {
            if let Ok(n) = std::env::var(format!("HORIZON_DOWNLOAD_{name}"))
                .unwrap_or_default()
                .parse::<u64>()
            {
                *value = std::time::Duration::from_secs(n.max(1));
            }
        }
        c
    }
}

#[derive(Clone, Debug)]
pub struct Metrics {
    pub counters: Counts,
    pub started: std::time::Instant,
}

pub struct Counts {
    pub submitted: std::sync::atomic::AtomicU64,
    pub active: std::sync::atomic::AtomicU64,
    pub connections: std::sync::atomic::AtomicU64,
    pub completed: std::sync::atomic::AtomicU64,
    pub failed: std::sync::atomic::AtomicU64,
    pub retried: std::sync::atomic::AtomicU64,
    pub bytes: std::sync::atomic::AtomicU64,
    pub total: std::sync::atomic::AtomicU64,
    pub verified: std::sync::atomic::AtomicU64,
    pub file_micros: std::sync::atomic::AtomicU64,
}

impl std::fmt::Debug for Counts {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.snapshot().fmt(f)
    }
}
impl Default for Counts {
    fn default() -> Self {
        CountsCopy {
            submitted: 0,
            active: 0,
            connections: 0,
            completed: 0,
            failed: 0,
            retried: 0,
            bytes: 0,
            total: 0,
            verified: 0,
            file_micros: 0,
        }
        .into()
    }
}

#[derive(Clone, Debug)]
pub struct CountsCopy {
    pub submitted: u64,
    pub active: u64,
    pub connections: u64,
    pub completed: u64,
    pub failed: u64,
    pub retried: u64,
    pub bytes: u64,
    pub total: u64,
    pub verified: u64,
    pub file_micros: u64,
}

impl Counts {
    pub fn snapshot(&self) -> CountsCopy {
        CountsCopy {
            submitted: self.submitted.load(::std::sync::atomic::Ordering::Relaxed),
            active: self.active.load(::std::sync::atomic::Ordering::Relaxed),
            connections: self.connections.load(::std::sync::atomic::Ordering::Relaxed),
            completed: self.completed.load(::std::sync::atomic::Ordering::Relaxed),
            failed: self.failed.load(::std::sync::atomic::Ordering::Relaxed),
            retried: self.retried.load(::std::sync::atomic::Ordering::Relaxed),
            bytes: self.bytes.load(::std::sync::atomic::Ordering::Relaxed),
            total: self.total.load(::std::sync::atomic::Ordering::Relaxed),
            verified: self.verified.load(::std::sync::atomic::Ordering::Relaxed),
            file_micros: self.file_micros.load(::std::sync::atomic::Ordering::Relaxed),
        }
    }
}

impl Clone for Counts {
    fn clone(&self) -> Self {
        CountsCopy {
            submitted: self.submitted.load(::std::sync::atomic::Ordering::Relaxed),
            active: self.active.load(::std::sync::atomic::Ordering::Relaxed),
            connections: self.connections.load(::std::sync::atomic::Ordering::Relaxed),
            completed: self.completed.load(::std::sync::atomic::Ordering::Relaxed),
            failed: self.failed.load(::std::sync::atomic::Ordering::Relaxed),
            retried: self.retried.load(::std::sync::atomic::Ordering::Relaxed),
            bytes: self.bytes.load(::std::sync::atomic::Ordering::Relaxed),
            total: self.total.load(::std::sync::atomic::Ordering::Relaxed),
            verified: self.verified.load(::std::sync::atomic::Ordering::Relaxed),
            file_micros: self.file_micros.load(::std::sync::atomic::Ordering::Relaxed),
        }
        .into()
    }
}

impl From<CountsCopy> for Counts {
    fn from(c: CountsCopy) -> Self {
        Counts {
            submitted: std::sync::atomic::AtomicU64::new(c.submitted),
            active: std::sync::atomic::AtomicU64::new(c.active),
            connections: std::sync::atomic::AtomicU64::new(c.connections),
            completed: std::sync::atomic::AtomicU64::new(c.completed),
            failed: std::sync::atomic::AtomicU64::new(c.failed),
            retried: std::sync::atomic::AtomicU64::new(c.retried),
            bytes: std::sync::atomic::AtomicU64::new(c.bytes),
            total: std::sync::atomic::AtomicU64::new(c.total),
            verified: std::sync::atomic::AtomicU64::new(c.verified),
            file_micros: std::sync::atomic::AtomicU64::new(c.file_micros),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Progress {
    pub active: u64,
    pub connections: u64,
    pub completed: u64,
    pub pending: u64,
    pub failed: u64,
    pub retried: u64,
    pub downloaded_bytes: u64,
    pub total_bytes: u64,
    pub verified_bytes: u64,
    pub elapsed: std::time::Duration,
    pub last_file_elapsed: std::time::Duration,
    pub mib_per_second: f64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Failure {
    pub message: String,
    pub retry: bool,
    pub after: std::time::Duration,
    pub range: bool,
}

impl Failure {
    pub fn permanent(message: impl ToString) -> Self {
        Self {
            message: message.to_string(),
            retry: false,
            after: std::time::Duration::ZERO,
            range: false,
        }
    }
    pub fn transient(message: impl ToString) -> Self {
        Self {
            retry: true,
            ..Self::permanent(message)
        }
    }
    pub fn range(message: impl ToString) -> Self {
        Self {
            range: true,
            ..Self::permanent(message)
        }
    }
}

impl From<std::io::Error> for Failure {
    fn from(e: std::io::Error) -> Self {
        Self::permanent(e)
    }
}

impl From<reqwest::Error> for Failure {
    fn from(e: reqwest::Error) -> Self {
        Self {
            retry: e.is_timeout()
                || e.is_connect()
                || e.is_body()
                || e.is_decode()
                || e.is_request(),
            ..Self::permanent(e.without_url())
        }
    }
}

pub fn build_client(config: &Config, proxy: Option<&str>) -> Result<Client, Failure> {
    let mut builder = Client::builder()
        .user_agent(concat!("horizon-mojang-download/", env!("CARGO_PKG_VERSION")))
        .connect_timeout(config.connect_timeout)
        .read_timeout(config.read_timeout)
        .pool_max_idle_per_host(config.per_host)
        .redirect(redirect::Policy::none())
        .no_proxy();
    if let Some(proxy) = proxy {
        let url = Url::parse(proxy).map_err(Failure::permanent)?;
        if !matches!(
            url.scheme(),
            "http" | "https" | "socks4" | "socks4a" | "socks5" | "socks5h"
        ) {
            return Err(Failure::permanent("Unsupported proxy scheme"));
        }
        builder = builder.proxy(Proxy::all(proxy)?);
    }
    builder.build().map_err(Into::into)
}

pub fn proxy_address(spec: String) -> String {
    match spec.split_once("://") {
        Some(("socks" | "socks5", address)) => format!("socks5h://{address}"),
        Some(_) => spec,
        None => format!("http://{spec}"),
    }
}

pub fn progress_of(metrics: &Metrics) -> Progress {
    let c = &metrics.counters;
    let active = c.active.load(std::sync::atomic::Ordering::Relaxed);
    let completed = c.completed.load(std::sync::atomic::Ordering::Relaxed);
    let failed = c.failed.load(std::sync::atomic::Ordering::Relaxed);
    let bytes = c.bytes.load(std::sync::atomic::Ordering::Relaxed);
    let submitted = c.submitted.load(std::sync::atomic::Ordering::Relaxed);
    let total = c.total.load(std::sync::atomic::Ordering::Relaxed);
    let verified = c.verified.load(std::sync::atomic::Ordering::Relaxed);
    let retried = c.retried.load(std::sync::atomic::Ordering::Relaxed);
    let elapsed = metrics.started.elapsed();
    let last_file_elapsed = std::time::Duration::from_micros(
        c.file_micros.load(std::sync::atomic::Ordering::Relaxed),
    );
    Progress {
        active,
        connections: c.connections.load(std::sync::atomic::Ordering::Relaxed),
        completed,
        pending: submitted.saturating_sub(completed + failed + active),
        failed,
        retried,
        downloaded_bytes: bytes,
        total_bytes: total,
        verified_bytes: verified,
        elapsed,
        last_file_elapsed,
        mib_per_second: if elapsed.as_secs_f64() > 0.0 {
            bytes as f64 / 1_048_576.0 / elapsed.as_secs_f64()
        } else {
            0.0
        },
    }
}
