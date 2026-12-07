use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("warn"));
    tracing_subscriber::fmt().with_env_filter(filter).init();

    let exit_code = diffread::cli::execute().await;
    if exit_code != 0 {
        std::process::exit(exit_code);
    }
}
