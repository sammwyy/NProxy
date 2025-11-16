#![cfg(feature = "scripts")]
use rquickjs::{Context, Runtime, Value};
use hyper::{Body, Request, Response};
use crate::scripts::middleware::MiddlewareHook;
use std::fs;

pub struct JsHook {
    code: String,
}

impl JsHook {
    pub fn new(code: String) -> Self { Self { code } }
}

impl MiddlewareHook for JsHook {
    fn on_request(&self, mut req: Request<Body>) -> Request<Body> {
        let rt = Runtime::new().ok();
        if rt.is_none() { return req; }
        let rt = rt.unwrap();
        let ctx = Context::full(&rt).ok();
        if ctx.is_none() { return req; }
        let ctx = ctx.unwrap();
        let _ = ctx.with(|ctx| {
            let _ = ctx.eval::<(), _>(self.code.as_str());
            if let Ok(Value::Object(obj)) = ctx.globals().get("on_request") {
                let func: rquickjs::Function = obj.try_into().ok()?;
                if let Ok(res) = func.call::<rquickjs::Undefined, Value>(()) {
                    if let Some(o) = res.as_object() {
                        let mut iter = o.props::<String, String>().ok()?;
                        while let Some((k, v)) = iter.next().transpose().ok()? {
                            if let Ok(hv) = http::HeaderValue::from_str(&v) {
                                req.headers_mut().insert(k.parse().unwrap_or(http::header::HeaderName::from_static("x-js")), hv);
                            }
                        }
                    }
                }
            }
            Some(())
        });
        req
    }
    fn on_response(&self, mut resp: Response<Body>) -> Response<Body> {
        let rt = Runtime::new().ok();
        if rt.is_none() { return resp; }
        let rt = rt.unwrap();
        let ctx = Context::full(&rt).ok();
        if ctx.is_none() { return resp; }
        let ctx = ctx.unwrap();
        let _ = ctx.with(|ctx| {
            let _ = ctx.eval::<(), _>(self.code.as_str());
            if let Ok(Value::Object(obj)) = ctx.globals().get("on_response") {
                let func: rquickjs::Function = obj.try_into().ok()?;
                if let Ok(res) = func.call::<rquickjs::Undefined, Value>(()) {
                    if let Some(o) = res.as_object() {
                        let mut iter = o.props::<String, String>().ok()?;
                        while let Some((k, v)) = iter.next().transpose().ok()? {
                            if let Ok(hv) = http::HeaderValue::from_str(&v) {
                                resp.headers_mut().insert(k.parse().unwrap_or(http::header::HeaderName::from_static("x-js")), hv);
                            }
                        }
                    }
                }
            }
            Some(())
        });
        resp
    }
}

pub fn load_js_hook(path: String) -> Option<JsHook> {
    let code = fs::read_to_string(path).ok()?;
    Some(JsHook::new(code))
}