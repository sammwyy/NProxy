use axum::response::Response;
use axum::http;
use bytes::Bytes;
use hyper::{body::to_bytes, Body, Client, Request, StatusCode, Uri};
use hyper::client::HttpConnector;

use crate::config::server_config::ServerLocationConfig;
use crate::cache::{CacheStore};
use crate::cache::memory::MemoryCacheStore;
use crate::cache::disk::DiskCacheStore;
use std::sync::Arc;
use crate::lb::{BalancerState, UpstreamState, pick_round_robin, pick_least_connections, pick_weighted_round_robin, get_or_init_state, get_or_init_client, inc_conn, dec_conn, start_health_checks};
use std::io::Write;
use flate2::write::GzEncoder;
use flate2::Compression;
use brotli::CompressorWriter;

fn build_target_uri(req: &Request<Body>, base: &str) -> Result<Uri, http::uri::InvalidUri> {
    let path = req.uri().path_and_query().map(|pq| pq.as_str()).unwrap_or("/");
    let uri_str = format!("{}{}", base.trim_end_matches('/'), path);
    uri_str.parse()
}

fn copy_request_headers(mut builder: http::request::Builder, req: &Request<Body>, location: &ServerLocationConfig) -> http::request::Builder {
    for (k, v) in req.headers().iter() {
        builder = builder.header(k, v);
    }

    if location.ip_forward.unwrap_or(true) {
        if let Some(addr) = req.headers().get("x-forwarded-for") {
            builder = builder.header("x-forwarded-for", addr);
        }
    }

    builder
}

pub async fn handle_proxy(req: Request<Body>, location: &ServerLocationConfig) -> Response<Body> {
    let cache_cfg = &location.cache;
    let mut cache: Option<Arc<dyn CacheStore>> = None;
    if let Some(cfg) = cache_cfg {
        if cfg.enabled.unwrap_or(false) {
            match cfg.strategy.as_deref() {
                Some("disk") => {
                    if let Some(path) = cfg.disk_path.as_ref() {
                        cache = Some(Arc::new(DiskCacheStore::new(std::path::PathBuf::from(path))));
                    }
                }
                _ => {
                    cache = Some(Arc::new(MemoryCacheStore::new()));
                }
            }
        }
    }

    let req_method = req.method().clone();
    let req_uri = req.uri().clone();
    let accept_enc_str = req.headers().get("accept-encoding").and_then(|v| v.to_str().ok()).unwrap_or("").to_string();
    if let Some(c) = cache.clone() {
        let key = build_cache_key(&req_method, &req_uri);
        if let Some(hit) = c.get(&key) {
            return hit.to_response();
        }
    }
    let target = location.proxy_to.as_ref();

    if target.is_none() {
        return Response::builder()
            .status(StatusCode::BAD_REQUEST)
            .body(Body::from("Proxy target not configured"))
            .unwrap();
    }

    let mut base = target.unwrap().clone();
    let mut client_key = "default".to_string();
    let mut state_opt: Option<BalancerState> = None;
    if let Some(lb) = &location.lb {
        if let Some(upstreams) = &lb.upstreams {
            client_key = format!("{}:{}", lb.strategy.clone().unwrap_or("round_robin".to_string()), upstreams.iter().map(|u| u.url.clone()).collect::<Vec<_>>().join("|"));
            let states = upstreams.iter().map(|u| {
                UpstreamState { url: u.url.clone(), weight: u.weight.unwrap_or(1), connections: 0, healthy: true, health_check: u.health_check.clone() }
            }).collect::<Vec<_>>();
            let state = get_or_init_state(&client_key, states).await;
            state_opt = Some(state.clone());
            let pick = match lb.strategy.as_deref() {
                Some("least_connections") => pick_least_connections(&state).await,
                Some("weighted") => pick_weighted_round_robin(&state).await,
                _ => pick_round_robin(&state).await,
            };
            if let Some(u) = pick { base = u; }
            let interval = lb.timeouts.as_ref().and_then(|t| t.read_ms).unwrap_or(5000);
            start_health_checks(client_key.clone(), state.clone(), interval).await;
        }
    }

    let uri = match build_target_uri(&req, &base) {
        Ok(u) => u,
        Err(_) => {
            return Response::builder()
                .status(StatusCode::BAD_REQUEST)
                .body(Body::from("Invalid proxy URI"))
                .unwrap();
        }
    };

    let client_arc = if let Some(lb) = &location.lb { get_or_init_client(&client_key, lb.pool.clone()).await } else {
        let mut connector = HttpConnector::new(); connector.enforce_http(false);
        Arc::new(Client::builder().build::<_, Body>(connector))
    };

    let mut builder = Request::builder()
        .method(req.method())
        .uri(uri);

    builder = copy_request_headers(builder, &req, location);

    // reuse saved method and uri after consuming body
    let body_bytes = match to_bytes(req.into_body()).await {
        Ok(b) => b,
        Err(_) => {
            return Response::builder()
                .status(StatusCode::BAD_REQUEST)
                .body(Body::from("Invalid request body"))
                .unwrap();
        }
    };

    let outbound = match builder.body(Body::from(body_bytes)) {
        Ok(r) => r,
        Err(_) => {
            return Response::builder()
                .status(StatusCode::BAD_REQUEST)
                .body(Body::from("Failed to build proxy request"))
                .unwrap();
        }
    };

    if let Some(state) = &state_opt { inc_conn(state, &base).await; }
    let call = client_arc.request(outbound);
    if let Some(lb) = &location.lb {
        if let Some(t) = &lb.timeouts {
            if let Some(ms) = t.read_ms {
                match tokio::time::timeout(std::time::Duration::from_millis(ms), call).await {
                Ok(Ok(res)) => {
                        let status = res.status();
                        let headers = res.headers().clone();
                        let upstream_ce = headers.get("content-encoding").and_then(|v| v.to_str().ok());
                        let accept_enc = accept_enc_str.as_str();
                        let mut chosen_enc: Option<&str> = None;
                        if upstream_ce.is_none() {
                            if let Some(cfg) = &location.compression { if cfg.enabled.unwrap_or(false) {
                                if let Some(algs) = &cfg.algorithms {
                                    let has_br = accept_enc.contains("br") && algs.iter().any(|a| a == "brotli" || a == "br");
                                    let has_gz = accept_enc.contains("gzip") && algs.iter().any(|a| a == "gzip");
                                    if has_br { chosen_enc = Some("br"); } else if has_gz { chosen_enc = Some("gzip"); }
                                }
                            }}
                        }
                        let body_bytes: Bytes = to_bytes(res.into_body()).await.unwrap_or(Bytes::new());
                        let mut resp_builder = Response::builder().status(status);
                        for (k, v) in headers.iter() {
                            if k.as_str().eq_ignore_ascii_case("content-length") || k.as_str().eq_ignore_ascii_case("content-encoding") { continue; }
                            resp_builder = resp_builder.header(k.clone(), v.clone());
                        }
                        let final_resp = if let Some(enc) = chosen_enc {
                            if enc == "br" {
                                let mut out = Vec::new();
                                let level = location.compression.as_ref().and_then(|c| c.level).unwrap_or(3);
                                {
                                    let mut w = CompressorWriter::new(&mut out, 4096, level, 20);
                                    let _ = w.write_all(&body_bytes);
                                }
                                resp_builder = resp_builder.header("content-encoding", "br").header("vary", "accept-encoding");
                                resp_builder.body(Body::from(out)).unwrap()
                            } else {
                                let mut w = GzEncoder::new(Vec::new(), Compression::default());
                                let _ = w.write_all(&body_bytes);
                                let out = w.finish().unwrap_or_default();
                                resp_builder = resp_builder.header("content-encoding", "gzip").header("vary", "accept-encoding");
                                resp_builder.body(Body::from(out)).unwrap()
                            }
                        } else {
                            resp_builder.body(Body::from(body_bytes.clone())).unwrap()
                        };
                        if let Some(c) = cache {
                            let ttl = location.cache.as_ref().and_then(|c| c.ttl_ms).unwrap_or(0);
                            if ttl > 0 && status.is_success() {
                                let mut cache_builder = Response::builder().status(status);
                                for (k, v) in headers.iter() {
                                    if k.as_str().eq_ignore_ascii_case("content-length") || k.as_str().eq_ignore_ascii_case("content-encoding") { continue; }
                                    cache_builder = cache_builder.header(k.clone(), v.clone());
                                }
                                let cache_resp = cache_builder.body(Body::from(body_bytes)).unwrap();
                                let cached = crate::cache::new_cached_response(cache_resp, ttl).await;
                                let key = build_cache_key(&req_method, &req_uri);
                                c.put(key, cached);
                            }
                        }
                        return final_resp;
                    }
                    _ => {
                        if let Some(state) = &state_opt { dec_conn(state, &base).await; }
                        return Response::builder().status(StatusCode::BAD_GATEWAY).body(Body::from("Upstream error")).unwrap();
                    }
                }
            }
        }
    }
    match call.await {
        Ok(res) => {
            let status = res.status();
            let headers = res.headers().clone();
            let upstream_ce = headers.get("content-encoding").and_then(|v| v.to_str().ok());
            let accept_enc = accept_enc_str.as_str();
            let mut chosen_enc: Option<&str> = None;
            if upstream_ce.is_none() {
                if let Some(cfg) = &location.compression { if cfg.enabled.unwrap_or(false) {
                    if let Some(algs) = &cfg.algorithms {
                        let has_br = accept_enc.contains("br") && algs.iter().any(|a| a == "brotli" || a == "br");
                        let has_gz = accept_enc.contains("gzip") && algs.iter().any(|a| a == "gzip");
                        if has_br { chosen_enc = Some("br"); } else if has_gz { chosen_enc = Some("gzip"); }
                    }
                }}
            }
            let body_bytes: Bytes = to_bytes(res.into_body()).await.unwrap_or(Bytes::new());
            let mut resp_builder = Response::builder().status(status);
            for (k, v) in headers.iter() {
                if k.as_str().eq_ignore_ascii_case("content-length") || k.as_str().eq_ignore_ascii_case("content-encoding") { continue; }
                resp_builder = resp_builder.header(k.clone(), v.clone());
            }
            let final_resp = if let Some(enc) = chosen_enc {
                if enc == "br" {
                    let mut out = Vec::new();
                    let level = location.compression.as_ref().and_then(|c| c.level).unwrap_or(3);
                    {
                        let mut w = CompressorWriter::new(&mut out, 4096, level, 20);
                        let _ = w.write_all(&body_bytes);
                    }
                    resp_builder = resp_builder.header("content-encoding", "br").header("vary", "accept-encoding");
                    resp_builder.body(Body::from(out)).unwrap()
                } else {
                    let mut w = GzEncoder::new(Vec::new(), Compression::default());
                    let _ = w.write_all(&body_bytes);
                    let out = w.finish().unwrap_or_default();
                    resp_builder = resp_builder.header("content-encoding", "gzip").header("vary", "accept-encoding");
                    resp_builder.body(Body::from(out)).unwrap()
                }
            } else {
                resp_builder.body(Body::from(body_bytes.clone())).unwrap()
            };
            // optional cache
            if let Some(c) = cache {
                let ttl = location
                    .cache
                    .as_ref()
                    .and_then(|c| c.ttl_ms)
                    .unwrap_or(0);
                if ttl > 0 && status.is_success() {
                    let mut cache_builder = Response::builder().status(status);
                    for (k, v) in headers.iter() {
                        if k.as_str().eq_ignore_ascii_case("content-length") || k.as_str().eq_ignore_ascii_case("content-encoding") { continue; }
                        cache_builder = cache_builder.header(k.clone(), v.clone());
                    }
                    let cache_resp = cache_builder.body(Body::from(body_bytes)).unwrap();
                    let cached = crate::cache::new_cached_response(cache_resp, ttl).await;
                    let key = build_cache_key(&req_method, &req_uri);
                    c.put(key, cached);
                }
            }
            if let Some(state) = &state_opt { dec_conn(state, &base).await; }
            final_resp
        }
        _ => {
            if let Some(state) = &state_opt { dec_conn(state, &base).await; }
            Response::builder()
            .status(StatusCode::BAD_GATEWAY)
            .body(Body::from("Upstream error"))
            .unwrap()
        }
    }
}
pub fn build_cache_key(method: &http::Method, uri: &http::Uri) -> String {
    format!("{}:{}", method, uri)
}
