use hyper::{Body, Response, StatusCode};
pub mod memory;
pub mod disk;
use std::time::{Duration, Instant};

#[derive(Clone)]
pub struct CachedResponse {
    pub status: StatusCode,
    pub headers: Vec<(String, String)>,
    pub body: bytes::Bytes,
    pub expires_at: Instant,
}

impl CachedResponse {
    pub fn to_response(&self) -> Response<Body> {
        let mut builder = Response::builder().status(self.status);
        for (k, v) in self.headers.iter() {
            builder = builder.header(k, v);
        }
        builder.body(Body::from(self.body.clone())).unwrap()
    }
}

pub trait CacheStore: Send + Sync {
    fn get(&self, key: &str) -> Option<CachedResponse>;
    fn put(&self, key: String, resp: CachedResponse);
    fn purge(&self, key: &str);
}

pub async fn new_cached_response(resp: Response<Body>, ttl_ms: u64) -> CachedResponse {
    let status = resp.status();
    let headers = resp
        .headers()
        .iter()
        .map(|(k, v)| (k.as_str().to_string(), v.to_str().unwrap_or("").to_string()))
        .collect::<Vec<_>>();
    let body = hyper::body::to_bytes(resp.into_body()).await.unwrap_or(bytes::Bytes::new());
    CachedResponse {
        status,
        headers,
        body,
        expires_at: Instant::now() + Duration::from_millis(ttl_ms),
    }
}