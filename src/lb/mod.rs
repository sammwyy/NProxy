use std::sync::Arc;
use tokio::sync::Mutex;
use std::collections::{HashMap, HashSet};
use once_cell::sync::Lazy;
use hyper::{Client, Body};
use hyper::client::HttpConnector;
use crate::config::server_config::{LocationPoolConfig};

#[derive(Clone, Default)]
pub struct UpstreamState {
    pub url: String,
    pub weight: u32,
    pub connections: usize,
    pub healthy: bool,
    pub health_check: Option<String>,
}

#[derive(Clone, Default)]
pub struct BalancerState {
    pub upstreams: Arc<Mutex<Vec<UpstreamState>>>,
    pub rr_index: Arc<Mutex<usize>>,
}

impl BalancerState {
    pub fn new(upstreams: Vec<UpstreamState>) -> Self {
        Self { upstreams: Arc::new(Mutex::new(upstreams)), rr_index: Arc::new(Mutex::new(0)) }
    }
}

pub static LB_STATES: Lazy<Mutex<HashMap<String, BalancerState>>> = Lazy::new(|| Mutex::new(HashMap::new()));
pub static LB_CLIENTS: Lazy<Mutex<HashMap<String, Arc<Client<HttpConnector, Body>>>>> = Lazy::new(|| Mutex::new(HashMap::new()));
pub static LB_HEALTH_STARTED: Lazy<Mutex<HashSet<String>>> = Lazy::new(|| Mutex::new(HashSet::new()));
pub static LB_FAILS: Lazy<Mutex<HashMap<String, u32>>> = Lazy::new(|| Mutex::new(HashMap::new()));
pub static LB_SUCCESSES: Lazy<Mutex<HashMap<String, u32>>> = Lazy::new(|| Mutex::new(HashMap::new()));

pub async fn get_or_init_state(key: &str, upstreams: Vec<UpstreamState>) -> BalancerState {
    let mut map = LB_STATES.lock().await;
    if let Some(s) = map.get(key) { return s.clone(); }
    let s = BalancerState::new(upstreams);
    map.insert(key.to_string(), s.clone());
    s
}

pub async fn get_or_init_client(key: &str, pool: Option<LocationPoolConfig>) -> Arc<Client<HttpConnector, Body>> {
    let mut map = LB_CLIENTS.lock().await;
    if let Some(c) = map.get(key) { return c.clone(); }
    let mut builder = Client::builder();
    if let Some(p) = pool {
        if let Some(idle) = p.max_idle { builder.pool_max_idle_per_host(idle); }
        // hyper 0.14 no explicit max_open; rely on defaults
    }
    let mut connector = HttpConnector::new();
    connector.enforce_http(false);
    let client: Client<HttpConnector, Body> = builder.build::<_, Body>(connector);
    let arc = Arc::new(client);
    map.insert(key.to_string(), arc.clone());
    arc
}

pub async fn set_healthy(state: &BalancerState, url: &str, healthy: bool) {
    let mut ups = state.upstreams.lock().await;
    for u in ups.iter_mut() {
        if u.url == url { u.healthy = healthy; }
    }
}

pub async fn inc_conn(state: &BalancerState, url: &str) {
    let mut ups = state.upstreams.lock().await;
    for u in ups.iter_mut() {
        if u.url == url { u.connections += 1; }
    }
}

pub async fn dec_conn(state: &BalancerState, url: &str) {
    let mut ups = state.upstreams.lock().await;
    for u in ups.iter_mut() {
        if u.url == url && u.connections > 0 { u.connections -= 1; }
    }
}

pub async fn start_health_checks(key: String, state: BalancerState, interval_ms: u64) {
    {
        let mut started = LB_HEALTH_STARTED.lock().await;
        if started.contains(&key) { return; }
        started.insert(key.clone());
    }
    let _handle = tokio::spawn(async move {
        loop {
            let ups = { state.upstreams.lock().await.clone() };
            for u in ups.iter() {
                let target = if let Some(path) = &u.health_check { format!("{}{}", u.url, path) } else { u.url.clone() };
                let client = reqwest::Client::new();
                let res = if u.health_check.is_some() { client.head(&target).send().await } else { client.get(&target).send().await };
                let healthy = res.map(|r| r.status().is_success()).unwrap_or(false);
                if healthy {
                    let mut succ = LB_SUCCESSES.lock().await;
                    let mut fails = LB_FAILS.lock().await;
                    let e = succ.entry(u.url.clone()).or_insert(0);
                    *e = (*e).saturating_add(1);
                    fails.insert(u.url.clone(), 0);
                    if *e >= 2 { set_healthy(&state, &u.url, true).await; }
                } else {
                    let mut fails = LB_FAILS.lock().await;
                    let mut succ = LB_SUCCESSES.lock().await;
                    let e = fails.entry(u.url.clone()).or_insert(0);
                    *e = (*e).saturating_add(1);
                    succ.insert(u.url.clone(), 0);
                    if *e >= 3 { set_healthy(&state, &u.url, false).await; }
                }
            }
            tokio::time::sleep(std::time::Duration::from_millis(interval_ms)).await;
        }
    });
}

pub async fn pick_round_robin(state: &BalancerState) -> Option<String> {
    let ups = state.upstreams.lock().await;
    if ups.is_empty() { return None; }
    let mut idx = state.rr_index.lock().await;
    let n = ups.len();
    for _ in 0..n {
        let i = *idx % n;
        *idx = *idx + 1;
        if ups[i].healthy { return Some(ups[i].url.clone()); }
    }
    Some(ups[0].url.clone())
}

pub async fn pick_least_connections(state: &BalancerState) -> Option<String> {
    let ups = state.upstreams.lock().await;
    let mut best: Option<&UpstreamState> = None;
    for u in ups.iter().filter(|u| u.healthy) {
        if best.map(|b| u.connections < b.connections).unwrap_or(true) { best = Some(u); }
    }
    best.map(|u| u.url.clone())
}

pub async fn pick_weighted_round_robin(state: &BalancerState) -> Option<String> {
    let ups = state.upstreams.lock().await;
    if ups.is_empty() { return None; }
    let mut list: Vec<&UpstreamState> = Vec::new();
    for u in ups.iter().filter(|u| u.healthy) {
        for _ in 0..u.weight.max(1) { list.push(u); }
    }
    if list.is_empty() { return Some(ups[0].url.clone()); }
    let index = (*state.rr_index.lock().await) % list.len();
    Some(list[index].url.clone())
}