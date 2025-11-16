use axum::response::Response;
use hyper::{Body, Request, StatusCode, Method};
use hyper::header::{self, HeaderValue};
use crate::config::server_config::{ServerLocationConfig};

fn has_sqli(query: &str) -> bool {
    let ql = query.to_ascii_lowercase();
    ql.contains(" or 1=1") || ql.contains(" union select ") || ql.contains("--")
        || ql.contains("or%201%3d1") || ql.contains("union%20select")
}

pub fn preflight(req: &Request<Body>, location: &ServerLocationConfig) -> Option<Response<Body>> {
    if let Some(sec) = &location.security {
        if let Some(sqli) = &sec.sqli_filter { if sqli.enabled.unwrap_or(false) {
            if let Some(q) = req.uri().query() { if has_sqli(q) {
                return Some(Response::builder().status(StatusCode::FORBIDDEN).body(Body::from("Blocked by SQLi filter")).unwrap());
            } }
        }}
        if let Some(xss) = &sec.xss_filter { if xss.enabled.unwrap_or(false) {
            if let Some(q) = req.uri().query() {
                if q.contains("<script") || q.contains("</script>") { return Some(Response::builder().status(StatusCode::BAD_REQUEST).body(Body::from("XSS content detected")).unwrap()); }
            }
        }}
    }
    None
}

pub fn cors_preflight(req: &Request<Body>, location: &ServerLocationConfig) -> Option<Response<Body>> {
    if req.method() == Method::OPTIONS {
        if let Some(sec) = &location.security {
            if let Some(cors) = &sec.cors {
                let origin = req.headers().get("origin").and_then(|v| v.to_str().ok()).unwrap_or("*");
                let allow_origin = if let Some(origins) = &cors.allow_origin { if origins.len() == 1 && origins[0] == "*" { "*" } else { origin } } else { "*" };
                let allow_methods = if let Some(ms) = &cors.allow_methods { if ms.len() == 1 && ms[0] == "*" { "*".to_string() } else { ms.join(",") } } else { "GET,POST,PUT,PATCH,DELETE,OPTIONS".to_string() };
                let req_headers = req.headers().get("access-control-request-headers").and_then(|v| v.to_str().ok()).unwrap_or("");
                let allow_headers = if let Some(hs) = &cors.allow_headers { if hs.len() == 1 && hs[0] == "*" { req_headers.to_string() } else { hs.join(",") } } else { req_headers.to_string() };
                let mut builder = Response::builder().status(StatusCode::NO_CONTENT);
                builder = builder.header("access-control-allow-origin", allow_origin);
                builder = builder.header("access-control-allow-methods", allow_methods);
                if !allow_headers.is_empty() { builder = builder.header("access-control-allow-headers", allow_headers); }
                if let Some(age) = cors.max_age { builder = builder.header("access-control-max-age", age.to_string()); }
                return Some(builder.body(Body::empty()).unwrap());
            }
        }
    }
    None
}

pub fn add_security_headers(mut resp: Response<Body>, location: &ServerLocationConfig) -> Response<Body> {
    let headers = resp.headers_mut();
    headers.insert("x-content-type-options", HeaderValue::from_static("nosniff"));
    headers.insert("x-frame-options", HeaderValue::from_static("SAMEORIGIN"));
    if let Some(sec) = &location.security {
        if let Some(cors) = &sec.cors {
            if let Some(origins) = &cors.allow_origin { if origins.len() == 1 && origins[0] == "*" { headers.insert("access-control-allow-origin", HeaderValue::from_static("*")); } }
            if let Some(methods) = &cors.allow_methods { if methods.len() == 1 && methods[0] == "*" { headers.insert("access-control-allow-methods", HeaderValue::from_static("*")); } }
            if let Some(hs) = &cors.allow_headers { if hs.len() == 1 && hs[0] == "*" { headers.insert("access-control-allow-headers", HeaderValue::from_static("*")); } }
        }
    }
    // sanitize header values to prevent header injection
    let mut to_remove: Vec<header::HeaderName> = Vec::new();
    for (k, v) in resp.headers().iter() {
        if let Some(val) = v.to_str().ok() {
            if val.contains("\r") || val.contains("\n") { to_remove.push(k.clone()); }
        }
    }
    for k in to_remove.into_iter() { resp.headers_mut().remove(k); }
    resp
}