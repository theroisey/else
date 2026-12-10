use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::process::ExitCode;
use std::sync::Arc;
use std::time::Duration;

use roisey_else::app::{AppState, router};
use roisey_else::auth::mailer::{LogMailer, Mailer, SmtpMailer};
use roisey_else::config::Config;
use roisey_else::db::Db;

fn env_or(key: &str, default: &str) -> String {
    std::env::var(key).unwrap_or_else(|_| default.to_owned())
}

fn http_address() -> SocketAddr {
    env_or("HTTP_ADDRESS", "0.0.0.0:8080")
        .parse()
        .expect("HTTP_ADDRESS must be host:port")
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str).unwrap_or("serve") {
        "serve" => serve(),
        "health" => health(),
        "create-admin" => create_admin(&args[1..]),
        "backup" => backup(&args[1..]),
        "import" => import(&args[1..]),
        other => {
            eprintln!("unknown command: {other}");
            ExitCode::from(2)
        }
    }
}

fn serve() -> ExitCode {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()),
        )
        .init();
    let config = match Config::from_env() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::from(2);
        }
    };
    let db = match Db::open(&config.data_dir.join("else.db")) {
        Ok(db) => db,
        Err(e) => {
            eprintln!("database: {e}");
            return ExitCode::FAILURE;
        }
    };
    let mailer: Arc<dyn Mailer> = match (&config.smtp, config.dev) {
        (Some(smtp), _) => match SmtpMailer::new(smtp) {
            Ok(m) => Arc::new(m),
            Err(e) => {
                eprintln!("{e}");
                return ExitCode::from(2);
            }
        },
        (None, true) => Arc::new(LogMailer::new(
            std::env::var_os("ELSE_TEST_CODE_FILE").map(std::path::PathBuf::from),
        )),
        (None, false) => {
            eprintln!("SMTP_HOST is required (set ELSE_DEV=1 only for local development)");
            return ExitCode::from(2);
        }
    };
    let vapid = match roisey_else::push::load_or_create_vapid(
        &config.data_dir,
        std::env::var("VAPID_PRIVATE_KEY").ok().as_deref(),
    ) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("VAPID key: {e}");
            return ExitCode::FAILURE;
        }
    };
    let push = Arc::new(roisey_else::push::WebPushSender::new(
        vapid,
        &config.public_origin,
    ));
    let runtime = tokio::runtime::Runtime::new().expect("tokio runtime");
    runtime.block_on(async {
        let addr = config.http_address;
        let state = AppState::new(db, config, mailer, push);
        let mail_health = state.mail_health.clone();
        roisey_else::jobs::spawn(state.clone());
        let listener = tokio::net::TcpListener::bind(addr).await.expect("bind");
        tracing::info!(%addr, "listening");
        axum::serve(
            listener,
            router(state).into_make_service_with_connect_info::<SocketAddr>(),
        )
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await
        .expect("server");
        mail_health.drain(Duration::from_secs(10)).await;
    });
    ExitCode::SUCCESS
}

/// Value following `--name` in `args`.
fn flag_value<'a>(args: &'a [String], name: &str) -> Option<&'a str> {
    args.iter()
        .position(|a| a == name)
        .and_then(|i| args.get(i + 1))
        .map(String::as_str)
}

fn open_data_db() -> Result<Db, ExitCode> {
    let dir = env_or("DATA_DIR", "/data");
    Db::open(&std::path::Path::new(&dir).join("else.db")).map_err(|e| {
        eprintln!("database: {e}");
        ExitCode::FAILURE
    })
}

/// `else create-admin --email E --name N [--force]`
fn create_admin(args: &[String]) -> ExitCode {
    let (Some(email), Some(name)) = (flag_value(args, "--email"), flag_value(args, "--name"))
    else {
        eprintln!("usage: else create-admin --email <email> --name <name> [--force]");
        return ExitCode::from(2);
    };
    let force = args.iter().any(|a| a == "--force");
    let db = match open_data_db() {
        Ok(db) => db,
        Err(code) => return code,
    };
    let runtime = tokio::runtime::Runtime::new().expect("tokio runtime");
    match runtime.block_on(roisey_else::cli::create_admin(&db, email, name, force)) {
        Ok(_) => {
            println!("admin created");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

/// `else backup <dest>`
fn backup(args: &[String]) -> ExitCode {
    let Some(dest) = args.first() else {
        eprintln!("usage: else backup <dest>");
        return ExitCode::from(2);
    };
    let data_dir = env_or("DATA_DIR", "/data");
    match roisey_else::backup::run(std::path::Path::new(&data_dir), std::path::Path::new(dest)) {
        Ok(out) => {
            println!("backup written to {}", out.display());
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

/// `else import --from <legacy.db> --data <dir>`: exit 0 clean, 1 differences, 2 refused.
/// Prints counts and the report path only; names and amounts stay in the report.
fn import(args: &[String]) -> ExitCode {
    let (Some(from), Some(data)) = (flag_value(args, "--from"), flag_value(args, "--data")) else {
        eprintln!("usage: else import --from <legacy.db> --data <dir>");
        return ExitCode::from(2);
    };
    let tz: chrono_tz::Tz = match env_or("APP_TIMEZONE", "Europe/Istanbul").parse() {
        Ok(tz) => tz,
        Err(_) => {
            eprintln!("APP_TIMEZONE: unknown IANA time zone");
            return ExitCode::from(2);
        }
    };
    match roisey_else::import::run(std::path::Path::new(from), std::path::Path::new(data), tz) {
        Ok(s) => {
            for (area, n) in &s.counts {
                println!("imported: {area} {n}");
            }
            println!("report: {}", s.report_path.display());
            println!("differences: {}", s.differences);
            if s.differences == 0 {
                ExitCode::SUCCESS
            } else {
                ExitCode::from(1)
            }
        }
        Err(e) => {
            eprintln!("import refused: {e}");
            ExitCode::from(2)
        }
    }
}

/// Container health probe: plain HTTP GET to the local listener.
fn health() -> ExitCode {
    let port = http_address().port();
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let ok = (|| -> std::io::Result<bool> {
        let mut s = TcpStream::connect_timeout(&addr, Duration::from_secs(3))?;
        s.set_read_timeout(Some(Duration::from_secs(3)))?;
        s.write_all(b"GET /health HTTP/1.0\r\nHost: localhost\r\n\r\n")?;
        let mut buf = [0u8; 64];
        let n = s.read(&mut buf)?;
        Ok(buf[..n].windows(3).any(|w| w == b"200"))
    })()
    .unwrap_or(false);
    if ok {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
