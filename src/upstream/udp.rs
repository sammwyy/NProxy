use tokio::net::UdpSocket;
use anyhow::Result;
use std::net::SocketAddr;

pub async fn start_udp_proxy(listen: &str, upstream: &str, buf_size: usize) -> Result<()> {
    let socket = UdpSocket::bind(listen).await?;
    let upstream_addr: SocketAddr = upstream.parse()?;
    let upstream_sock = UdpSocket::bind("0.0.0.0:0").await?;
    upstream_sock.connect(upstream_addr).await?;
    let mut buf = vec![0u8; buf_size];
    let mut resp = vec![0u8; buf_size];
    loop {
        let (len, from) = socket.recv_from(&mut buf).await?;
        let _ = upstream_sock.send(&buf[..len]).await?;
        match upstream_sock.recv(&mut resp).await {
            Ok(n) => { let _ = socket.send_to(&resp[..n], from).await?; }
            Err(_) => {}
        }
    }
}