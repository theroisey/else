# Cutover from the legacy Else to the rewrite

This runbook switches production from the legacy app to the rewrite (issue #11). Every
step that touches production needs the owner's explicit go-ahead at that moment.

Values the owner decides, from spec §15:

| Placeholder | Meaning |
|---|---|
| `<host>` | Server that runs the new stack |
| `<origin>` | Public URL, e.g. `https://else.example.com`, served by the TLS reverse proxy |
| `<legacy-dir>` | Directory of the legacy compose project (`name: roisey-else`) |
| `<new-dir>` | A new, separate directory for this repo's `docker-compose.yml` |

## 0. Before the day: pin the legacy image

Both apps publish as `ghcr.io/theroisey/else:latest`. Since the rewrite's CI started
pushing `latest`, **pulling `latest` in the legacy directory (`make update`,
`docker compose pull`) would replace the legacy app with the rewrite.** Do not update
the legacy stack any more.

Keep the image that legacy production runs today, so it can come back:

```sh
cd <legacy-dir>
docker inspect else --format '{{.Image}}'           # the running image id
docker tag <image-id> roisey-else-legacy:final
docker save roisey-else-legacy:final | gzip > ~/roisey-else-legacy-final.tar.gz
```

Then edit the legacy `docker-compose.yml` to use `image: roisey-else-legacy:final`, so
an accidental `up` cannot pull the rewrite. Copy the `.tar.gz` off the host.

## 1. Rehearse

1. Take a fresh legacy backup (step 2). Do not stop anything yet.
2. Run a dry-run import as described in `docs/import.md`.
3. Repeat until the report is clean and every exception has a decision:
   - partner exceptions;
   - catch-up billing;
   - placeholder emails.
4. Note the totals of the **Check: Clients** section; step 6 compares against them.

## 2. Final legacy backup

1. Announce a short freeze: no one records payments or requests in the legacy app from
   now on.
2. Run the legacy checkpoint inside its volume (legacy README, "checkpoint").
3. Stop the legacy app:

   ```sh
   cd <legacy-dir> && docker compose stop
   ```

4. Copy the database out of the stopped volume as a single file:

   ```sh
   docker run --rm -v roisey-else-data:/v:ro -v "$PWD":/out alpine \
     sh -c 'apk add --no-cache sqlite >/dev/null && sqlite3 /v/else.sqlite3 ".backup /out/legacy-final.db"'
   sha256sum legacy-final.db > legacy-final.db.sha256
   ```

5. Archive `legacy-final.db`, its checksum and the legacy checkpoint off-host, and never
   modify them. Keep the `roisey-else-data` volume too; nothing below writes to it.

## 3. Import into the new volume

```sh
cd <new-dir>
docker compose run --rm -v "$PWD/legacy-final.db":/legacy/legacy-final.db:ro \
  else import --from /legacy/legacy-final.db --data /data
```

- **Exit 0** with a report the owner has read: go on.
- **Exit 1 or 2:** stop and go to Rollback.
  - The new volume is now not empty, so before the next attempt remove it with
    `docker volume rm <project>_else_next_data`. `docker volume ls` shows the exact
    name; the project is the directory name.
  - That volume holds only the import; the legacy data is untouched.

Copy `/data/import-report.md` out of the volume for the record. The image is
`scratch`, so there is no shell; read the report with a throwaway container instead:

```sh
docker run --rm -v <project>_else_next_data:/data:ro alpine cat /data/import-report.md > import-report.md
```

## 4. Configure and start

Create `<new-dir>/.env` with these values. Write it before step 3, because
`docker compose run` reads it too:

| Variable | Value |
|---|---|
| `PUBLIC_ORIGIN` | `<origin>`, exactly as the browser sends it |
| `ELSE_TAG` | the `sha-…` tag of the tested build, not `latest` |
| `SMTP_HOST`, `SMTP_PORT`, `SMTP_SECURITY` | the relay legacy used |
| `SMTP_USERNAME`, `SMTP_PASSWORD` (or `SMTP_PASSWORD_FILE`) | as in legacy. Leave empty for an IP-authorized relay |
| `SMTP_FROM` | legacy `SMTP_FROM_ADDRESS` |
| `TRUST_PROXY` | `true`. The proxy must append the client IP to `X-Forwarded-For` |
| `APP_TIMEZONE` | `Europe/Istanbul`, unless the owner says otherwise |

Then:

```sh
docker compose up -d
docker compose ps                                   # healthy
```

Point the reverse proxy for `<origin>` at `127.0.0.1:${APP_PORT:-8080}`. The legacy app
is stopped, so the port is free.

## 5. People

1. Every legacy staff member is now an admin. Each signs in with an email code at
   `<origin>`.
2. Do not run `create-admin`, unless no imported admin can receive mail.
3. Under **Users**, use **Change email** to replace each partner's placeholder address
   with the real one. The partner then signs in with a code. No other email is sent.
4. Invite client users from the report's **Client contacts** list as the owner decides.

## 6. Post-cutover checks

All of these must pass before the freeze ends:

- [ ] An admin signs in. A partner with a real email signs in and sees only their own
      services.
- [ ] **Money:** per client and currency, the Clients page totals match the report's
      **Check: Clients** "Imported" column, for example "remaining".
- [ ] The partner page balance matches the report's **Check: Partners** row.
- [ ] The **Catch-up billing** list matches the new charges that appeared on first
      start, and nothing else.
- [ ] **Requests:** the count matches. Open one imported request; its thread order and
      attachments look right. Download one file and compare its sha256 with the
      report's **Check: Files** row.
- [ ] **Backups:** run `docker compose exec else /else backup /data/backups/first-day`
      and copy the result off-host.

## Rollback

Rollback is possible at any point before new data is written in the rewrite. After
that, new payments or requests would have to be re-entered in legacy by hand.

1. In `<new-dir>`, run `docker compose down`. Keep the volume for diagnosis.
2. Point the reverse proxy back at the legacy port.
3. Start legacy:

   ```sh
   cd <legacy-dir> && docker compose up -d
   ```

   It uses `image: roisey-else-legacy:final` from step 0. If that image is gone, load it
   with `gunzip -c roisey-else-legacy-final.tar.gz | docker load`.
4. Legacy starts on its untouched `roisey-else-data` volume. If that volume was lost,
   restore `legacy-final.db` (check it with `sha256sum -c`) or the legacy checkpoint.

To roll the rewrite back to an earlier build, set `ELSE_TAG` to an earlier `sha-…` tag
and run `docker compose up -d`.
