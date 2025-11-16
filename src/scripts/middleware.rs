use hyper::{Body, Request, Response};
use crate::config::server_config::ServerLocationConfig;

pub trait MiddlewareHook: Send + Sync {
    fn on_request(&self, req: Request<Body>) -> Request<Body>;
    fn on_response(&self, resp: Response<Body>) -> Response<Body>;
}

#[derive(Default)]
pub struct MiddlewareRegistry {
    hooks: Vec<Box<dyn MiddlewareHook>>, 
}

impl MiddlewareRegistry {
    pub fn new() -> Self { Self { hooks: Vec::new() } }
    pub fn register(&mut self, hook: Box<dyn MiddlewareHook>) { self.hooks.push(hook); }
    pub fn apply_request(&self, mut req: Request<Body>) -> Request<Body> {
        for h in self.hooks.iter() { req = h.on_request(req); }
        req
    }
    pub fn apply_response(&self, mut resp: Response<Body>) -> Response<Body> {
        for h in self.hooks.iter() { resp = h.on_response(resp); }
        resp
    }

    pub fn new_from_location(location: &ServerLocationConfig) -> Self {
        let reg = MiddlewareRegistry::new();
        if let Some(_scripts) = &location.scripts {
            #[cfg(feature = "scripts")]
            {
                if let Some(js_paths) = &scripts.js {
                    for p in js_paths.iter() {
                        if let Some(h) = crate::scripts::js::load_js_hook(p.to_string()) { reg.register(Box::new(h)); }
                    }
                }
                if let Some(py_paths) = &scripts.py {
                    for p in py_paths.iter() {
                        if let Some(h) = crate::scripts::py::load_py_hook(p.to_string()) { reg.register(Box::new(h)); }
                    }
                }
            }
        }
        reg
    }
}