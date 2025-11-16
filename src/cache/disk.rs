use super::{CacheStore, CachedResponse};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::PathBuf;
use std::time::{Duration, Instant};

#[derive(Clone)]
pub struct DiskCacheStore {
    root: PathBuf,
}

impl DiskCacheStore {
    pub fn new(root: PathBuf) -> Self {
        fs::create_dir_all(&root).ok();
        Self { root }
    }

    fn key_path(&self, key: &str) -> PathBuf {
        let mut hasher = Sha256::new();
        hasher.update(key.as_bytes());
        let hash = format!("{:x}", hasher.finalize());
        self.root.join(hash)
    }
}

impl CacheStore for DiskCacheStore {
    fn get(&self, key: &str) -> Option<CachedResponse> {
        let path = self.key_path(key);
        let meta_path = path.with_extension("meta");
        let body_path = path.with_extension("body");
        let meta = fs::read_to_string(&meta_path).ok()?;
        let parts: Vec<&str> = meta.splitn(3, "\n").collect();
        if parts.len() < 3 { return None; }
        let status: u16 = parts[0].parse().ok()?;
        let expires_ms: u128 = parts[1].parse().ok()?;
        let headers_raw = parts[2];
        let headers: Vec<(String, String)> = headers_raw
            .split("\r\n")
            .filter(|l| !l.is_empty())
            .map(|l| {
                let mut it = l.splitn(2, ": ");
                (it.next().unwrap_or("").to_string(), it.next().unwrap_or("").to_string())
            })
            .collect();
        let body = fs::read(&body_path).ok()?;
        let expires_at = Instant::now() + Duration::from_millis(expires_ms as u64);
        if expires_at <= Instant::now() { return None; }
        Some(CachedResponse { status: hyper::StatusCode::from_u16(status).ok()?, headers, body: bytes::Bytes::from(body), expires_at })
    }

    fn put(&self, key: String, resp: CachedResponse) {
        let path = self.key_path(&key);
        let meta_path = path.with_extension("meta");
        let body_path = path.with_extension("body");
        let headers_raw = resp.headers.iter().map(|(k,v)| format!("{}: {}\r\n", k, v)).collect::<String>();
        let expires_ms = resp.expires_at.duration_since(Instant::now()).as_millis();
        let meta = format!("{}\n{}\n{}", resp.status.as_u16(), expires_ms, headers_raw);
        let _ = fs::write(&meta_path, meta);
        let _ = fs::write(&body_path, resp.body);
    }

    fn purge(&self, key: &str) {
        let path = self.key_path(key);
        let _ = fs::remove_file(path.with_extension("meta"));
        let _ = fs::remove_file(path.with_extension("body"));
    }
}