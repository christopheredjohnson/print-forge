use std::{net::SocketAddr, path::PathBuf};

use anyhow::{Context, Result, bail};
use clap::Parser;
use print_forge_studio_server::{StudioConfig, router};

/// Serve the Print Forge Studio editor and its engine API.
#[derive(Debug, Parser)]
#[command(name = "print-forge-studio", version)]
struct Args {
    /// Address to listen on.
    #[arg(long, default_value = "127.0.0.1:8787")]
    bind: SocketAddr,
    /// Directory that template asset paths (fonts, images) resolve against.
    #[arg(long, default_value = "examples")]
    asset_dir: PathBuf,
    /// Directory where Studio projects are stored.
    #[arg(long, default_value = "output/studio-projects")]
    project_dir: PathBuf,
    /// Built editor (apps/studio/dist) to serve at `/`. Omit to serve the API only.
    #[arg(long)]
    static_dir: Option<PathBuf>,
}

#[tokio::main]
async fn main() -> Result<()> {
    let args = Args::parse();
    if !args.asset_dir.is_dir() {
        bail!(
            "asset directory {} does not exist",
            args.asset_dir.display()
        );
    }
    if let Some(dir) = &args.static_dir
        && !dir.join("index.html").is_file()
    {
        bail!(
            "static directory {} has no index.html; run `npm run build` in apps/studio first",
            dir.display()
        );
    }
    let asset_dir = args
        .asset_dir
        .canonicalize()
        .with_context(|| format!("failed to resolve {}", args.asset_dir.display()))?;

    let listener = tokio::net::TcpListener::bind(args.bind)
        .await
        .with_context(|| format!("failed to listen on {}", args.bind))?;
    eprintln!(
        "Print Forge Studio listening on http://{} (assets: {}, projects: {})",
        listener.local_addr()?,
        asset_dir.display(),
        args.project_dir.display()
    );

    let app = router(StudioConfig {
        asset_dir,
        project_dir: args.project_dir,
        static_dir: args.static_dir,
    });
    axum::serve(listener, app)
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await
        .context("server failed")
}
