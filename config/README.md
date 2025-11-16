# Example Config

Minimal root file (`config.toml`):

```toml
include = ["./sites/*"]
```

Example site (`config/sites/default.toml`):

```toml
[[server]]
listen = "0.0.0.0:80"
server_name = "localhost"

[[server.location]]
path = "/api"
proxy_to = "http://127.0.0.1:8080"
ip_forward = true
host_forward = true
trust_proxy = true

[server.location.compression]
enabled = true
algorithms = ["gzip","brotli"]
level = 3

[server.location.lb]
strategy = "round_robin"
[[server.location.lb.upstreams]]
url = "http://127.0.0.1:8080"
health_check = "/hc"
[[server.location.lb.upstreams]]
url = "http://127.0.0.1:8081"
health_check = "/hc"
timeouts.read_ms = 2000
pool.max_idle = 10

[server.location.security.cors]
allow_origin = ["*"]
allow_methods = ["GET","POST","OPTIONS"]
allow_headers = ["*"]
max_age = 600

[server.location.security.xss_filter]
enabled = true
[server.location.security.sqli_filter]
enabled = true

[[server.location]]
path = "/assets"
root = "c:/var/www/html"
index = "index.html"
fallback = "404.html"

[server.location.cache]
enabled = true
strategy = "memory"
ttl_ms = 10000
disk_path = "./.nproxy-cache"

[server.location.compression]
enabled = true
algorithms = ["gzip","brotli"]
level = 3

[[server.location]]
path = "/"
root = "c:/var/www/html"
rewrite = "index.html"

# Optional TCP/UDP listeners
tcp_listen = "0.0.0.0:9000"
udp_listen = "0.0.0.0:9001"
udp_buffer_size = 65536
```

Notes:
- All blocks are optional and backward compatible.
- Compression is applied per location based on `Accept-Encoding`.
- Health checks use `HEAD` on `upstreams.health_check` path when provided.
