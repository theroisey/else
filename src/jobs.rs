//! Background jobs that run inside the server process (spec §3).

use std::time::Duration;

use crate::app::AppState;
use crate::domain::{charges, clock};

/// Generates due charges at startup and then every hour.
pub fn spawn(state: AppState) {
    tokio::spawn(async move {
        let mut tick = tokio::time::interval(Duration::from_secs(3600));
        loop {
            tick.tick().await;
            let today = clock::today(&state.config);
            match state.db.write(move |tx| charges::generate(tx, today)).await {
                Ok(0) => {}
                Ok(n) => tracing::info!(charges = n, "generated charges"),
                Err(e) => tracing::error!(error = %e, "charge generation failed"),
            }
        }
    });
}
