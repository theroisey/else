//! The signed-in user's profile and preferences.

use axum::extract::State;
use axum::routing::get;
use axum::{Json, Router};
use rusqlite::params;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::app::AppState;
use crate::audit;
use crate::auth::{Actor, Writer};
use crate::db::DbError;
use crate::error::{ApiError, ApiJson};

pub fn routes() -> Router<AppState> {
    Router::new().route("/api/me", get(me).patch(update))
}

fn profile(c: &rusqlite::Connection, actor: &Actor) -> Result<Value, DbError> {
    let mut v = c.query_row(
        "SELECT u.id, u.name, u.email, u.role, u.client_id, c.name, u.locale, u.theme
         FROM users u LEFT JOIN clients c ON c.id = u.client_id WHERE u.id = ?1",
        [&actor.user_id],
        |r| {
            Ok(json!({
                "id": r.get::<_, String>(0)?,
                "name": r.get::<_, String>(1)?,
                "email": r.get::<_, String>(2)?,
                "role": r.get::<_, String>(3)?,
                "client_id": r.get::<_, Option<String>>(4)?,
                "client_name": r.get::<_, Option<String>>(5)?,
                "locale": r.get::<_, String>(6)?,
                "theme": r.get::<_, String>(7)?,
            }))
        },
    )?;
    v["csrf"] = json!(actor.csrf);
    v["view_as"] = match &actor.view_as {
        Some(view) => c.query_row(
            "SELECT u.id, u.name, u.role, u.client_id, c.name
             FROM users u LEFT JOIN clients c ON c.id = u.client_id WHERE u.id = ?1",
            [&view.user_id],
            |r| {
                Ok(json!({
                    "id": r.get::<_, String>(0)?,
                    "name": r.get::<_, String>(1)?,
                    "role": r.get::<_, String>(2)?,
                    "client_id": r.get::<_, Option<String>>(3)?,
                    "client_name": r.get::<_, Option<String>>(4)?,
                }))
            },
        )?,
        None => Value::Null,
    };
    Ok(v)
}

async fn me(State(state): State<AppState>, actor: Actor) -> Result<Json<Value>, ApiError> {
    let mut v = state.db.read(move |c| profile(c, &actor)).await?;
    // The UI's "today" (date defaults and limits) follows APP_TIMEZONE, like the server's checks.
    v["today"] = json!(crate::domain::clock::today(&state.config).to_string());
    // Reminder times are entered and shown in APP_TIMEZONE, whatever the browser's zone.
    v["timezone"] = json!(state.config.timezone.name());
    Ok(Json(v))
}

#[derive(Deserialize, Clone, Copy)]
#[serde(rename_all = "lowercase")]
enum Locale {
    Tr,
    En,
    Ro,
    De,
    Fr,
}

#[derive(Deserialize, Clone, Copy)]
#[serde(rename_all = "lowercase")]
enum Theme {
    System,
    Light,
    Dark,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct UpdateBody {
    locale: Option<Locale>,
    theme: Option<Theme>,
    name: Option<String>,
}

async fn update(
    State(state): State<AppState>,
    w: Writer,
    ApiJson(body): ApiJson<UpdateBody>,
) -> Result<Json<Value>, ApiError> {
    let actor = w.actor().clone();
    let name = match body.name.as_deref().map(str::trim) {
        Some(n) if n.is_empty() || n.chars().count() > 100 => {
            return Err(ApiError::Invalid("name_required"));
        }
        other => other.map(str::to_owned),
    };
    let locale = body.locale.map(|l| match l {
        Locale::Tr => "tr",
        Locale::En => "en",
        Locale::Ro => "ro",
        Locale::De => "de",
        Locale::Fr => "fr",
    });
    let theme = body.theme.map(|t| match t {
        Theme::System => "system",
        Theme::Light => "light",
        Theme::Dark => "dark",
    });
    let out = state
        .db
        .write(move |tx| {
            tx.execute(
                "UPDATE users SET locale = COALESCE(?1, locale), theme = COALESCE(?2, theme),
                                  name = COALESCE(?4, name) WHERE id = ?3",
                params![locale, theme, actor.user_id, name],
            )?;
            audit::record(tx, &actor, "me.updated", "user", &actor.user_id)?;
            profile(tx, &actor)
        })
        .await?;
    Ok(Json(out))
}
