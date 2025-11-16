use axum::{extract::State, response::Response};
use hyper::{Body, Request, StatusCode};

use crate::{
    config::server_config::{ServerConfig, ServerLocationConfig},
    worker::Worker,
};

use super::{http_proxy::handle_proxy, http_static::handle_static};
use crate::security::{preflight, add_security_headers};
use crate::scripts::middleware::MiddlewareRegistry;

pub async fn handle_location(
    req: Request<Body>,
    location: &ServerLocationConfig,
) -> Response<Body> {
    let mut req = req;
    if let Some(resp) = crate::security::cors_preflight(&req, location) {
        return resp;
    }
    if let Some(block) = preflight(&req, location) {
        return add_security_headers(block, location);
    }
    let root = &location.root;
    let proxy_to = &location.proxy_to;

    let registry = MiddlewareRegistry::new_from_location(location);

    req = registry.apply_request(req);

    if root.is_some() {
        let resp = handle_static(req, location).await;
        return registry.apply_response(add_security_headers(resp, location));
    } else if proxy_to.is_some() {
        let resp = handle_proxy(req, location).await;
        return registry.apply_response(add_security_headers(resp, location));
    }

    return Response::builder()
        .status(StatusCode::BAD_REQUEST)
        .body(Body::from(format!(
            "Error: No handle for location: {}",
            req.uri(),
        )))
        .unwrap();
}

pub async fn handle_server(req: Request<Body>, server: &ServerConfig) -> Response<Body> {
    let path = req.uri();

    for location in server.locations.as_ref().unwrap() {
        if path.path().starts_with(&location.path) {
            return handle_location(req, location).await;
        }
    }

    return Response::builder()
        .status(StatusCode::NOT_FOUND)
        .body(Body::from(format!(
            "Error: Location Not Found, Path: {}",
            req.uri(),
        )))
        .unwrap();
}

pub async fn handle_request(
    State(mut worker): State<Worker>,
    req: Request<Body>,
) -> Response<Body> {
    // Host getter.
    let host_header = req.headers().get("host");
    let host: &str;

    if host_header.is_some() {
        host = host_header.unwrap().to_str().unwrap();
    } else {
        host = "";
    }

    // Server getter.
    let mut server = worker.get_site(host.to_string());

    if server.is_none() {
        server = worker.get_default_site();
    }

    if server.is_some() {
        handle_server(req, server.unwrap()).await
    } else {
        return Response::builder()
            .status(StatusCode::NOT_FOUND)
            .body(Body::from(format!(
                "Error: Server Not Found, Host: {}, Path: {}",
                host,
                req.uri(),
            )))
            .unwrap();
    }
}
