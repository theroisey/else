//! Background jobs that run inside the server process (spec §3).

use std::time::Duration;

use crate::app::AppState;
use crate::domain::{charges, clock};
use crate::files;

/// Generates due charges, purges stale uploads and auto-approves deliveries at startup and then every hour.
pub fn spawn(state: AppState) {
    tokio::spawn(push_worker(state.clone()));
    tokio::spawn(reminder_worker(state.clone()));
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
            match state
                .db
                .write(move |tx| crate::routes::recurring::generate(tx, today))
                .await
            {
                Ok(0) => {}
                Ok(n) => tracing::info!(tasks = n, "generated recurring tasks"),
                Err(e) => tracing::error!(error = %e, "recurring task generation failed"),
            }
            let dir = state.config.data_dir.clone();
            let cutoff = chrono::Utc::now() - chrono::Duration::hours(24);
            match state
                .db
                .write(move |tx| files::purge_staged(tx, &dir, cutoff))
                .await
            {
                Ok(0) => {}
                Ok(n) => tracing::info!(files = n, "purged stale uploads"),
                Err(e) => tracing::error!(error = %e, "upload purge failed"),
            }
            let now = chrono::Utc::now();
            match state
                .db
                .write(move |tx| crate::routes::requests::auto_approve(tx, now))
                .await
            {
                Ok(0) => {}
                Ok(n) => {
                    tracing::info!(requests = n, "auto-approved deliveries");
                    state.push_wake.notify_one();
                }
                Err(e) => tracing::error!(error = ?e, "auto-approval failed"),
            }
        }
    });
}

/// Fires due reminders every minute and wakes the push worker when any fired.
async fn reminder_worker(state: AppState) {
    let mut tick = tokio::time::interval(Duration::from_secs(60));
    loop {
        tick.tick().await;
        let now = chrono::Utc::now();
        match state
            .db
            .write(move |tx| crate::routes::reminders::fire_due(tx, now))
            .await
        {
            Ok(0) => {}
            Ok(n) => {
                tracing::info!(reminders = n, "fired reminders");
                state.push_wake.notify_one();
            }
            Err(e) => tracing::error!(error = %e, "reminder firing failed"),
        }
    }
}

/// Sends pending notifications as web push when woken, and every 30 seconds.
async fn push_worker(state: AppState) {
    loop {
        tokio::select! {
            _ = state.push_wake.notified() => {}
            _ = tokio::time::sleep(Duration::from_secs(30)) => {}
        }
        loop {
            match crate::push::drain(&state).await {
                Ok(100) => continue,
                Ok(_) => break,
                Err(e) => {
                    tracing::error!(error = %e, "push drain failed");
                    break;
                }
            }
        }
    }
}
