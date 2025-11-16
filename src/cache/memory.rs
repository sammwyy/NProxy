use super::{CacheStore, CachedResponse};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;
use std::time::Instant;

#[derive(Clone)]
pub struct MemoryCacheStore {
    inner: Arc<RwLock<HashMap<String, CachedResponse>>>,
}

impl MemoryCacheStore {
    pub fn new() -> Self {
        Self { inner: Arc::new(RwLock::new(HashMap::new())) }
    }
}

impl CacheStore for MemoryCacheStore {
    fn get(&self, key: &str) -> Option<CachedResponse> {
        let fut = async {
            let map = self.inner.read().await;
            map.get(key).cloned()
        };
        let mut v = futures::executor::block_on(fut);
        if let Some(c) = v.clone() {
            if c.expires_at <= Instant::now() {
                let fut = async {
                    let mut map = self.inner.write().await;
                    map.remove(key);
                };
                let _ = futures::executor::block_on(fut);
                v = None;
            }
        }
        v
    }

    fn put(&self, key: String, resp: CachedResponse) {
        let fut = async {
            let mut map = self.inner.write().await;
            map.insert(key, resp);
        };
        let _ = futures::executor::block_on(fut);
    }

    fn purge(&self, key: &str) {
        let fut = async {
            let mut map = self.inner.write().await;
            map.remove(key);
        };
        let _ = futures::executor::block_on(fut);
    }
}