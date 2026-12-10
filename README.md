# Roisey Else

Else is Roisey's internal system for client money, partner fee sharing, client requests and
work tracking. It has three roles: admin (Yönetici), partner (Ortak) and client (Müşteri).

It ships as one Rust binary (`else`) that serves the API and the React web app, with all
state in SQLite under `/data`.

## Run with Docker Compose

CI publishes `ghcr.io/theroisey/else:latest` on every push to `main`.

```sh
export PUBLIC_ORIGIN=https://else.example.com
docker compose pull
docker compose up -d
```

The app listens on `127.0.0.1:${APP_PORT:-8080}`. Put a TLS reverse proxy in front of it.

## Environment

| Variable | Default | Meaning |
|---|---|---|
| `ELSE_TAG` | `latest` | Image tag to run |
| `PUBLIC_ORIGIN` | — (required) | Public URL; must match the browser `Origin` exactly |
| `COOKIE_SECURE` | `true` | Set `false` only for local HTTP testing |
| `APP_TIMEZONE` | `Europe/Istanbul` | Time zone for dates and reminders |
| `APP_PORT` | `8080` | Host port bound on 127.0.0.1 |
| `SMTP_HOST` | — | SMTP relay for login codes |
| `SMTP_PORT` | by security: 587 / 465 / 25 | SMTP port |
| `SMTP_USERNAME` / `SMTP_PASSWORD` | — | SMTP credentials |
| `SMTP_FROM` | — | Sender address for login codes |
| `SMTP_SECURITY` | `starttls` | `starttls`, `tls` or `none` |
| `SMTP_PASSWORD_FILE` | — | Read the SMTP password from this file instead |
| `TRUST_PROXY` | `false` (compose: `true`) | Use the last `X-Forwarded-For` entry as client IP. Compose enables it because the port is loopback-only; the reverse proxy must append the real client IP to `X-Forwarded-For` |
| `ELSE_DEV` | — | `1` allows running without SMTP for local development only |
| `DATA_DIR` | `/data` | Database and uploaded files |
| `WEB_DIR` | `/app/web` | Built web app |
| `HTTP_ADDRESS` | `0.0.0.0:8080` | Listen address inside the container |

## Commands

```sh
else serve                                   # run the server (default)
else health                                  # container health probe
else backup <dest>                           # consistent copy of the database and files
else create-admin --email <e> --name <n>     # create the first admin
else import --from <legacy.db> --data <dir> # read-only legacy import, see docs/import.md
```

Backups are manual: `docker compose exec else /else backup /data/backups/<name>`.

Switching production from the legacy app: [docs/cutover.md](docs/cutover.md). Behind an existing reverse proxy and mail relay, use `deploy/proxied/docker-compose.yml`. Pin `ELSE_TAG` to an immutable `sha-<12 hex>` tag in production; `latest` moves on every push to `main`.

## Development

```sh
cargo test
cd web && npm ci && npm run dev
```

## License

MIT — see [LICENSE](LICENSE).
