use nproxy::start;

pub mod config;
pub mod handlers;
pub mod nproxy;
pub mod cache;
pub mod utils;
pub mod worker;
pub mod upstream;
pub mod scripts;
pub mod lb;
pub mod security;

#[tokio::main]
async fn main() {
    start().await;
}
