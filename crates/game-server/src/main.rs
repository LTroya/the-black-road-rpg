use std::sync::Arc;

use game_server::config::ServerConfig;
use game_server::start_server;
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| EnvFilter::new("game_server=info,info")),
        )
        .init();

    let config = ServerConfig::from_env().map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidInput, e))?;
    let (listener, router, rooms) = start_server(config).await?;
    let local_addr = listener.local_addr()?;

    tracing::info!(
        listen_addr = %local_addr,
        ws_url = %format!("ws://{local_addr}/ws"),
        health_url = %format!("http://{local_addr}/health"),
        "Black Road RPG Layer 2 game-server listening"
    );

    // On SIGTERM the rooms stop first: they send every hero home (which closes the WebSockets
    // graceful shutdown would otherwise wait on) and hand their loot to the flusher, which
    // `shutdown` waits for. No room can open after that.
    let stopping = Arc::clone(&rooms);
    axum::serve(listener, router)
        .with_graceful_shutdown(async move {
            shutdown_signal().await;
            tracing::info!("Shutting down: ending rooms and flushing loot");
            stopping.shutdown().await;
        })
        .await?;
    rooms.shutdown().await;

    tracing::info!("Game server shut down cleanly");
    Ok(())
}

async fn shutdown_signal() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };

    #[cfg(unix)]
    let terminate = async {
        if let Ok(mut sigterm) =
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        {
            sigterm.recv().await;
        }
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }
}
