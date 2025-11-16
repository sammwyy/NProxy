use serde::{Deserialize, Serialize};

#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ServerLocationConfig {
    pub path: String,

    // Static files
    pub root: Option<String>,
    pub index: Option<String>,
    pub fallback: Option<String>,
    pub rewrite: Option<String>,

    // Proxy
    pub proxy_to: Option<String>,
    pub ip_forward: Option<bool>,
    pub host_forward: Option<bool>,
    pub trust_proxy: Option<bool>,

    // Cache
    pub cache: Option<LocationCacheConfig>,

    // Compression
    pub compression: Option<LocationCompressionConfig>,

    // Load balancing
    pub lb: Option<LocationLoadBalancing>,

    // Security
    pub security: Option<LocationSecurityConfig>,

    // Scripts
    pub scripts: Option<LocationScripts>,
}

#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ServerConfig {
    // HTTP
    pub listen: Option<String>,
    pub server_name: Option<String>,

    // SSL
    pub listen_ssl: Option<String>,
    pub ssl_certificate: Option<String>,
    pub ssl_certificate_key: Option<String>,

    // Components
    #[serde(rename = "location")]
    pub locations: Option<Vec<ServerLocationConfig>>,

    // TCP/UDP optional listeners
    pub tcp_listen: Option<String>,
    pub udp_listen: Option<String>,
    pub udp_buffer_size: Option<usize>,
}

#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LocationCacheConfig {
    pub enabled: Option<bool>,
    pub ttl_ms: Option<u64>,
    pub strategy: Option<String>,
    pub disk_path: Option<String>,
}

#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LocationCompressionConfig {
    pub enabled: Option<bool>,
    pub level: Option<u32>,
    pub algorithms: Option<Vec<String>>, // gzip, brotli
}

#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UpstreamTarget {
    pub url: String,
    pub weight: Option<u32>,
    pub health_check: Option<String>,
}

#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LocationTimeouts {
    pub connect_ms: Option<u64>,
    pub read_ms: Option<u64>,
    pub write_ms: Option<u64>,
}

#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LocationPoolConfig {
    pub max_idle: Option<usize>,
    pub max_open: Option<usize>,
}

#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LocationLoadBalancing {
    pub strategy: Option<String>,
    pub upstreams: Option<Vec<UpstreamTarget>>,
    pub timeouts: Option<LocationTimeouts>,
    pub pool: Option<LocationPoolConfig>,
}

#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CorsConfig {
    pub allow_origin: Option<Vec<String>>,
    pub allow_methods: Option<Vec<String>>,
    pub allow_headers: Option<Vec<String>>,
    pub max_age: Option<u64>,
}

#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SecurityXssConfig {
    pub enabled: Option<bool>,
}

#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SecuritySqliConfig {
    pub enabled: Option<bool>,
}

#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LocationSecurityConfig {
    pub cors: Option<CorsConfig>,
    pub xss_filter: Option<SecurityXssConfig>,
    pub sqli_filter: Option<SecuritySqliConfig>,
}

#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LocationScripts {
    pub js: Option<Vec<String>>,
    pub py: Option<Vec<String>>,
    pub hooks: Option<Vec<String>>, // on_request, on_response, on_error
}
