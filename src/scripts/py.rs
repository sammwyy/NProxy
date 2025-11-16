#![cfg(feature = "scripts")]
use hyper::{Body, Request, Response};
use pyo3::prelude::*;
use crate::scripts::middleware::MiddlewareHook;
use std::fs;

pub struct PyHook {
    code: String,
}

impl PyHook {
    pub fn new(code: String) -> Self { Self { code } }
}

impl MiddlewareHook for PyHook {
    fn on_request(&self, mut req: Request<Body>) -> Request<Body> {
        Python::with_gil(|py| {
            let _ = py.run(self.code.as_str(), None, None);
            if let Ok(f) = py.eval("on_request if 'on_request' in globals() else None", None, None) {
                if !f.is_none() {
                    if let Ok(dict) = f.call0()?.extract::<pyo3::types::PyDict>() {
                        for (k, v) in dict.iter() {
                            let ks: String = k.extract()?;
                            let vs: String = v.extract()?;
                            if let Ok(hv) = http::HeaderValue::from_str(&vs) {
                                req.headers_mut().insert(ks.parse().unwrap_or(http::header::HeaderName::from_static("x-py")), hv);
                            }
                        }
                    }
                }
            }
            Ok(())
        }).ok();
        req
    }
    fn on_response(&self, mut resp: Response<Body>) -> Response<Body> {
        Python::with_gil(|py| {
            let _ = py.run(self.code.as_str(), None, None);
            if let Ok(f) = py.eval("on_response if 'on_response' in globals() else None", None, None) {
                if !f.is_none() {
                    if let Ok(dict) = f.call0()?.extract::<pyo3::types::PyDict>() {
                        for (k, v) in dict.iter() {
                            let ks: String = k.extract()?;
                            let vs: String = v.extract()?;
                            if let Ok(hv) = http::HeaderValue::from_str(&vs) {
                                resp.headers_mut().insert(ks.parse().unwrap_or(http::header::HeaderName::from_static("x-py")), hv);
                            }
                        }
                    }
                }
            }
            Ok(())
        }).ok();
        resp
    }
}

pub fn load_py_hook(path: String) -> Option<PyHook> {
    let code = fs::read_to_string(path).ok()?;
    Some(PyHook::new(code))
}