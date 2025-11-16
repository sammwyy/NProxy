# NProxy

TCP/UDP proxy, load balancer, cache and static content delivery.

## 🗺️ Roadmap

NProxy is still in development. Roadmap and current status:

- [X] Virtual hosts.
- [X] Multiple listeners.
- [X] Server static files.
  - [X] Rewrite rule.
  - [X] Fallback.
  - [X] Cache.
- [X] Reverse proxy.
  - [X] Cache.
- [X] TCP Upstream.
- [X] UDP Upstream.
- [X] Load balancing.
- [X] Compression.
- [X] Script API.
- [X] Security modules.
  - [X] CORS.
  - [X] XSS Filter.
  - [X] SQLi Filter.

## ⚙️ Configuration examples

Add reverse proxy with memory cache and compression:

```toml
[[server]]
listen = "0.0.0.0:80"
server_name = "*"

[[server.location]]
path = "/"
proxy_to = "http://127.0.0.1:8080"
ip_forward = true
host_forward = true

[server.location.cache]
enabled = true
strategy = "memory" # or "disk"
ttl_ms = 10000
disk_path = "./.nproxy-cache"

[server.location.compression]
enabled = true
algorithms = ["gzip","brotli"]
level = 3

[server.location.lb]
strategy = "round_robin" # or "least_connections" | "weighted"
timeouts.read_ms = 2000
pool.max_idle = 10
pool.max_open = 100
[[server.location.lb.upstreams]]
url = "http://127.0.0.1:8080"
weight = 1
[[server.location.lb.upstreams]]
url = "http://127.0.0.1:8081"
weight = 2

[server.location.security.cors]
allow_origin = ["*"]
allow_methods = ["*"]
allow_headers = ["*"]

[server.location.security.xss_filter]
enabled = true

[server.location.security.sqli_filter]
enabled = true
```

Enable TCP/UDP upstream listeners:

```toml
[[server]]
listen = "0.0.0.0:80"
tcp_listen = "0.0.0.0:9000"
udp_listen = "0.0.0.0:9001"

[[server.location]]
path = "/"
proxy_to = "127.0.0.1:8080" # target for TCP/UDP.
```

## 🔒 Security & CORS

- CORS preflight per location:

```toml
[server.location.security.cors]
allow_origin = ["*"]
allow_methods = ["GET","POST","OPTIONS"]
allow_headers = ["*"]
max_age = 600
```

- XSS/SQLi filters:

```toml
[server.location.security.xss_filter]
enabled = true
[server.location.security.sqli_filter]
enabled = true
```

## 🧩 Script API (JS/Python)

- Enable at build time: `cargo build --features scripts`
- Register hooks per location:

```toml
[server.location.scripts]
js = ["./scripts/modify_headers.js"]
py = ["./scripts/modify_headers.py"]
hooks = ["on_request","on_response"]
```

- Example `modify_headers.js`:

```js
function on_request() { return { "x-req-js": "1" } }
function on_response() { return { "x-resp-js": "1" } }
```

- Example `modify_headers.py`:

```py
def on_request():
    return { "x-req-py": "1" }
def on_response():
    return { "x-resp-py": "1" }
```

## 🗜️ Per-Location Compression

- Static files: gzip/brotli based on `Accept-Encoding`:

```toml
[server.location.compression]
enabled = true
algorithms = ["gzip","brotli"]
level = 3 # Brotli level
```

- Reverse proxy: gzip/brotli if upstream is not already encoded.

## ⚖️ Load Balancing & Health Checks

- Strategies: `round_robin`, `least_connections`, `weighted`.
- Health checks: HEAD/GET using `upstreams.health_check` path.
- Thresholds: healthy after 2 successes, unhealthy after 3 failures.

```toml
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
```

## 🧪 Testing & Benchmarks

- Unit and integration tests under `tests/`.
- Criterion benchmarks under `benches/`.
- Coverage (Linux): `cargo tarpaulin --out Html`

## 🤝 Contributing

Contributions, issues and feature requests are welcome!
Feel free to check [issues page](https://github.com/sammwyy/nproxy/issues).

## ❤️ Show your support

Give a ⭐️ if this project helped you!

Or buy me a coffee-latte 🙌

[Ko-fi](https://ko-fi.com/sammwy) | [Patreon](https://patreon.com/sammwy)

## 📝 License

Copyright © 2023 [Sammwy](https://github.com/sammwyy).  
This project is [Apache License](LICENSE) licensed.
