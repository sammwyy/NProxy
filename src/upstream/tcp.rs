use tokio::net::{TcpListener, TcpStream};
use tokio::io::copy_bidirectional;
use tokio::time::{timeout, Duration};
use std::net::SocketAddr;

pub async fn start_tcp_proxy(listen: &str, upstream: &str, connect_ms: Option<u64>, read_ms: Option<u64>, _write_ms: Option<u64>) -> anyhow::Result<()> {
    let listener: TcpListener = TcpListener::bind(listen).await?;
    loop {
        let (mut inbound, _) = listener.accept().await?;
        let upstream_addr: SocketAddr = upstream.parse()?;
        tokio::spawn(async move {
            let conn = if let Some(ms) = connect_ms { timeout(Duration::from_millis(ms), TcpStream::connect(upstream_addr)).await.ok().and_then(|r| r.ok()) } else { TcpStream::connect(upstream_addr).await.ok() };
            match conn {
                Some(mut outbound) => {
                    if let Some(ms) = read_ms {
                        let _ = timeout(Duration::from_millis(ms), copy_bidirectional(&mut inbound, &mut outbound)).await;
                    } else {
                        let _ = copy_bidirectional(&mut inbound, &mut outbound).await;
                    }
                }
                None => {}
            }
        });
    }
}