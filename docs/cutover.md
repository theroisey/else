# Cutover from the legacy Else to the rewrite

This runbook switches production from the legacy app to the rewrite (issue #11). It
fits the production host layout:
- a reverse proxy on a shared Docker network reaches the app by its container name `else`;
- login mail goes through a trusted relay on an internal network.

The compose file is `deploy/proxied/docker-compose.yml`. Host-specific values live in
its `.env` (template: `deploy/proxied/env.example`). Copy them from the legacy
container, never from this repo.

Every step that changes the host needs the owner's explicit go-ahead at that moment.
Commands run as root (`sudo -i`) on the host.

| Placeholder | Meaning |
|---|---|
| `<legacy-dir>` | Directory of the legacy compose project (its container is `else`) |
| `<legacy-data>` | Host directory behind the legacy data volume |
| `<new-dir>` | New directory holding `deploy/proxied/docker-compose.yml` and its `.env` |
| `<tag>` | The `sha-…` image tag to run, from GitHub Packages |

Find the first two with `docker inspect else`: the compose working directory label,
and the mount source.

## 0. Pin the legacy image

Both apps publish as `ghcr.io/theroisey/else:latest`, so pulling `latest` in
`<legacy-dir>` would replace the legacy app with the rewrite. Pin the image that runs
today:

```sh
id=$(docker inspect else --format '{{.Image}}')
docker tag "$id" roisey-else-legacy:final
docker save roisey-else-legacy:final | gzip > /root/roisey-else-legacy-final.tar.gz
sed -i 's#image: ghcr.io/theroisey/else:latest#image: roisey-else-legacy:final#' <legacy-dir>/docker-compose.yml
cd <legacy-dir> && docker compose config --images      # prints roisey-else-legacy:final
```

The container keeps running. Copy the `.tar.gz` off the host.

## 1. Prepare the new stack (legacy keeps running)

```sh
mkdir -p <new-dir> && cd <new-dir>
# put deploy/proxied/docker-compose.yml here, and .env from env.example
install -d -o 65532 -g 65532 -m 700 /opt/else-next     # DATA_PATH, must be empty
docker pull ghcr.io/theroisey/else:<tag>
docker compose config >/dev/null && echo config-ok
```

Fill `.env` from the legacy container's settings (`docker inspect else`). Never print
or copy passwords; the trusted relay needs none.

| New | From legacy |
|---|---|
| `PUBLIC_ORIGIN` | `AUTH_PUBLIC_ORIGIN` |
| `SMTP_HOST`, `SMTP_PORT`, `SMTP_SECURITY` | same names |
| `MAIL_RELAY_IP` | `SMTP_RELAY_IP` |
| `SMTP_FROM` | `SMTP_FROM_NAME <SMTP_FROM_ADDRESS>` |
| `MAIL_SENDER_IP` | the legacy container's fixed IP on the mail network |
| `PROXY_NETWORK`, `MAIL_NETWORK` | the legacy container's two networks |

`MAIL_SENDER_IP` is the address the relay trusts. Only one container can hold it, so the
new stack cannot start before the legacy container is removed in step 4.

## 2. Rehearse

The legacy app makes a consistent single-file copy while it runs. The copy is
`database.sqlite3` in rollback-journal mode, with no `-wal` file:

```sh
docker exec -e BACKUP_DIRECTORY=/var/lib/roisey-else/backups/rehearsal-1 else /roisey-else backup
```

Import it into a scratch directory, with no network:

```sh
install -d -o 65532 -g 65532 -m 700 /root/else-rehearsal-1
docker run --rm --network none --user 65532:65532 \
  -v <legacy-data>/backups/rehearsal-1/database.sqlite3:/legacy/legacy.db:ro \
  -v /root/else-rehearsal-1:/data \
  ghcr.io/theroisey/else:<tag> import --from /legacy/legacy.db --data /data
echo "exit=$?"
```

The owner reads `/root/else-rehearsal-1/import-report.md` on the host. The report holds
customer names, so do not paste it anywhere. Go on only when:
- the exit code is 0;
- every report section has a decision: partner exceptions, catch-up billing, placeholder
  emails.

Note the totals of **Check: Clients**; step 5 compares against them. Remove
`/root/else-rehearsal-1` afterwards.

## 3. Final legacy backup

1. Announce the freeze: no one records payments or requests in the legacy app from now on.
2. Take the final copy, still from the running app:

   ```sh
   docker exec -e BACKUP_DIRECTORY=/var/lib/roisey-else/backups/final else /roisey-else backup
   cd <legacy-data>/backups/final && sha256sum database.sqlite3 > database.sqlite3.sha256
   ```

3. Copy the whole `backups/final` bundle off the host, encrypted. It also holds the
   legacy keyring. Never modify it.

## 4. Import and switch

Import into the real data directory, with no network:

```sh
docker run --rm --network none --user 65532:65532 \
  -v <legacy-data>/backups/final/database.sqlite3:/legacy/legacy.db:ro \
  -v /opt/else-next:/data \
  ghcr.io/theroisey/else:<tag> import --from /legacy/legacy.db --data /data
echo "exit=$?"
```

- **Exit 0:** go on.
- **Exit 1 or 2:** stop. Empty `/opt/else-next` and fix the cause; the legacy app
  is untouched and still running.

Switch:

```sh
cd <legacy-dir> && docker compose down       # removes the container only, not the volume
cd <new-dir> && docker compose up -d
docker compose ps                            # healthy within a minute
docker stats --no-stream else                # memory, for a later mem_limit
```

The reverse proxy finds the new container by the same name `else`, so its config does
not change.

## 5. Checks before the freeze ends

- [ ] An admin signs in with an emailed code. This proves the relay path.
- [ ] Under **Users**, replace each partner's placeholder address with **Change email**.
      One partner signs in and sees only their own services.
- [ ] **Money:** per client and currency, the Clients page matches the report's
      **Check: Clients** "Imported" column.
- [ ] The partner balance matches **Check: Partners**.
- [ ] New charges from first start match the **Catch-up billing** list, and nothing
      else.
- [ ] **Requests:** the count matches. One imported thread shows the right order and
      attachments. One downloaded file's sha256 matches **Check: Files**.
- [ ] Take the first backup and copy it off the host:
      `docker exec else /else backup /data/backups/first-day`.

## Rollback

Rollback is clean until someone writes new data in the rewrite. After that, the new
entries must be re-entered in legacy by hand.

```sh
cd <new-dir> && docker compose down          # keeps /opt/else-next for diagnosis
cd <legacy-dir> && docker compose up -d      # roisey-else-legacy:final, untouched data
```

If the pinned image is gone, run
`gunzip -c /root/roisey-else-legacy-final.tar.gz | docker load` first. If the legacy
data is lost, restore the `backups/final` bundle with the legacy `make restore`.

To run an earlier rewrite build, set `ELSE_TAG` to an earlier `sha-…` tag and run
`docker compose up -d`.

## Done: 2026-12-10

- The cutover ran on 2026-12-10. The import reported zero differences, and the client
  totals matched the rehearsal.
- On first start, the generator billed the two catch-up charges that the report listed.
- The owner then decided to delete the legacy stack. This includes its data volume, the
  `backups/final` bundle and the pinned legacy image. **Rollback to legacy is no longer
  possible.** This is a deliberate exception to spec §12.1, which says to archive the
  legacy file.
- The rewrite was renamed from `else-next` to `else`:
  - compose project `else`, in `/root/docker/else`;
  - data in `/opt/else`;
  - the rewrite's own first backup in `/opt/else/backups/first-day/`.
- The "Rollback" section above now applies only to switching between rewrite builds
  (`ELSE_TAG`).

### Cloudflare cache rules

The site is behind Cloudflare. Only `/assets/` is cacheable, because its file names are
content-hashed. Everything else must bypass the cache:

1. `not starts_with(http.request.uri.path, "/assets/")`: **Bypass cache**.
   - This covers `/api/*`, including file downloads.
   - It also covers `/sw.js`, `/theme.js`, `/health` and every HTML route.
2. `starts_with(http.request.uri.path, "/assets/")`: **Eligible for cache**, with an edge
   and browser TTL of one year.

Never put a JavaScript challenge in front of `/api/*`: the app's `fetch` calls cannot
solve it.
