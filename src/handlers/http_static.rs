use std::{path::PathBuf, str::FromStr};

use axum::response::Response;
use hyper::{header, Body, Request, StatusCode};
use tokio_util::io::ReaderStream;
use tokio::io::BufReader;
use async_compression::tokio::bufread::{GzipEncoder, BrotliEncoder};

use crate::{config::server_config::ServerLocationConfig, utils::mimetype::get_mime_by_filename};
use crate::cache::{CacheStore};
use crate::cache::memory::MemoryCacheStore;
use crate::cache::disk::DiskCacheStore;
use std::sync::Arc;

pub async fn try_server_file(root: &PathBuf, resource: &String, encoding: Option<&str>) -> Option<Response<Body>> {
    if resource.contains("..") {
        return Some(
            Response::builder()
                .status(StatusCode::NOT_IMPLEMENTED)
                .body(Body::from(format!("Invalid path: {}", resource)))
                .unwrap(),
        );
    }

    let resource = resource.split("?").next().unwrap_or("");
    let file_path = &root.join(resource.replacen("/", "", 1));
    let file = match tokio::fs::File::open(file_path).await {
        Ok(file) => file,
        Err(_err) => return None,
    };

    let mut builder = Response::builder().status(StatusCode::OK);
    builder = builder.header(
        header::CONTENT_TYPE,
        get_mime_by_filename(file_path).unwrap_or("".to_string()),
    );

    let body = if let Some(enc) = encoding {
        let reader = BufReader::new(file);
        if enc == "br" {
            let enc_reader = BrotliEncoder::new(reader);
            builder = builder.header("content-encoding", "br");
            builder = builder.header("vary", "accept-encoding");
            Body::wrap_stream(ReaderStream::new(enc_reader))
        } else if enc == "gzip" {
            let enc_reader = GzipEncoder::new(reader);
            builder = builder.header("content-encoding", "gzip");
            builder = builder.header("vary", "accept-encoding");
            Body::wrap_stream(ReaderStream::new(enc_reader))
        } else {
            Body::wrap_stream(ReaderStream::new(reader))
        }
    } else {
        Body::wrap_stream(ReaderStream::new(file))
    };
    let response = builder.body(body).unwrap();

    return Some(response);
}

pub async fn handle_static(req: Request<Body>, location: &ServerLocationConfig) -> Response<Body> {
    let path = location.root.as_ref().unwrap();
    let root: PathBuf = PathBuf::from_str(path.as_str()).unwrap();
    let resource: String;
    let index = &location.index;
    let fallback = &location.fallback;
    let rewrite = &location.rewrite;

    if rewrite.is_some() {
        let rewrite = rewrite.as_ref().unwrap().as_str();
        resource = rewrite.replace("{path}", req.uri().path());
    } else {
        resource = req.uri().path().to_string();
    }

    let mut cache: Option<Arc<dyn CacheStore>> = None;
    if let Some(cfg) = &location.cache { if cfg.enabled.unwrap_or(false) {
        match cfg.strategy.as_deref() {
            Some("disk") => { if let Some(path) = cfg.disk_path.as_ref() { cache = Some(Arc::new(DiskCacheStore::new(std::path::PathBuf::from(path)))); } }
            _ => { cache = Some(Arc::new(MemoryCacheStore::new())); }
        }
    }}

    let accept_enc = req.headers().get("accept-encoding").and_then(|v| v.to_str().ok()).unwrap_or("");
    let mut chosen_enc: Option<&str> = None;
    if let Some(cfg) = &location.compression { if cfg.enabled.unwrap_or(false) {
        if let Some(algs) = &cfg.algorithms {
            let has_br = accept_enc.contains("br") && algs.iter().any(|a| a == "brotli" || a == "br");
            let has_gz = accept_enc.contains("gzip") && algs.iter().any(|a| a == "gzip");
            if has_br { chosen_enc = Some("br"); } else if has_gz { chosen_enc = Some("gzip"); }
        }
    }}

    if let Some(c) = cache.clone() {
        let key = format!("static:{}:{}", chosen_enc.unwrap_or("none"), resource);
        if let Some(hit) = c.get(&key) { return hit.to_response(); }
    }

    let mut response = try_server_file(&root, &resource, chosen_enc).await;
    let mut served_resource = resource.clone();

    if response.is_none() && index.is_some() {
        let index = index.as_ref().unwrap();
        let index_resource = format!("{}/{}", resource, index);
        response = try_server_file(&root, &index_resource, chosen_enc).await;
        if response.is_some() { served_resource = index_resource; }
    }

    if response.is_none() && fallback.is_some() {
        let fallback = fallback.as_ref().unwrap();
        response = try_server_file(&root, &fallback, chosen_enc).await;
        if response.is_some() { served_resource = fallback.clone(); }
    }

    if response.is_some() {
        let resp = response.unwrap();
        if let Some(c) = cache {
            let ttl = location.cache.as_ref().and_then(|c| c.ttl_ms).unwrap_or(0);
            if ttl > 0 && resp.status() == StatusCode::OK {
                if let Some(cache_resp) = try_server_file(&root, &served_resource, chosen_enc).await {
                    let cached = crate::cache::new_cached_response(cache_resp, ttl).await;
                    let key = format!("static:{}:{}", chosen_enc.unwrap_or("none"), served_resource);
                    c.put(key, cached);
                }
            }
        }
        return resp;
    } else {
        return Response::builder()
            .status(StatusCode::NOT_FOUND)
            .body(Body::from(format!("Resource not found: {}", resource,)))
            .unwrap();
    }
}
