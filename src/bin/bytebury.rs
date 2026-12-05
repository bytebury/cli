use std::process::ExitCode;

#[tokio::main]
async fn main() -> ExitCode {
    bytebury_cli::run().await
}
