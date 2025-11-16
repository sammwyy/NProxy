use futures::future;
use std::{collections::HashMap, env, path::PathBuf, sync::Mutex};

use crate::{config::config_loader, worker::Worker};
use crate::upstream::{tcp::start_tcp_proxy, udp::start_udp_proxy};
use tokio::task::JoinHandle;

fn get_cwd() -> PathBuf {
    env::current_dir().unwrap()
}

pub async fn start() -> Vec<Result<(), hyper::Error>> {
    let dir = get_cwd().join("config/config.toml");
    let config = config_loader::read_config_from_file(&dir).unwrap();

    let mut workers: HashMap<String, Mutex<Worker>> = HashMap::new();

    let mut tcp_udp_tasks: Vec<JoinHandle<()>> = Vec::new();
    for server in config.servers.unwrap() {
        let listen = &server.listen;
        let worker = workers.get(&listen.clone().unwrap());

        if worker.is_some() {
            let mut worker = worker.unwrap().lock().unwrap();
            worker.add_site(server.clone()).unwrap();
        } else {
            let mut worker = Worker::new(&listen.clone().unwrap());
            worker.add_site(server.clone()).unwrap();
            workers.insert(listen.clone().unwrap(), Mutex::new(worker));
        }

        if let Some(tcp) = server.tcp_listen.clone() {
            if let Some(locations) = &server.locations {
                if let Some(loc) = locations.first() {
                    let upstream = loc.proxy_to.clone().unwrap_or("127.0.0.1:8080".to_string());
                    let timeouts = loc.lb.as_ref().and_then(|lb| lb.timeouts.clone());
                    let connect_ms = timeouts.as_ref().and_then(|t| t.connect_ms);
                    let read_ms = timeouts.as_ref().and_then(|t| t.read_ms);
                    let write_ms = timeouts.as_ref().and_then(|t| t.write_ms);
                    let tcp_cl = tcp.clone();
                    let upstream_cl = upstream.clone();
                    let handle = tokio::spawn(async move {
                        let _ = start_tcp_proxy(&tcp_cl, &upstream_cl, connect_ms, read_ms, write_ms).await;
                    });
                    tcp_udp_tasks.push(handle);
                }
            }
        }

        if let Some(udp) = server.udp_listen.clone() {
            if let Some(locations) = &server.locations {
                if let Some(loc) = locations.first() {
                    let upstream = loc.proxy_to.clone().unwrap_or("127.0.0.1:8080".to_string());
                    let buf_size = server.udp_buffer_size.unwrap_or(65536);
                    let udp_cl = udp.clone();
                    let upstream_cl = upstream.clone();
                    let handle = tokio::spawn(async move {
                        let _ = start_udp_proxy(&udp_cl, &upstream_cl, buf_size).await;
                    });
                    tcp_udp_tasks.push(handle);
                }
            }
        }
    }

    let tasks: Vec<_> = workers
        .iter_mut()
        .map(|entry| {
            let mutex = entry.1;
            let worker = mutex.get_mut().unwrap();
            let future = worker.to_owned().start();
            return future;
        })
        .collect();

    future::join_all(tasks).await
}
