# Else Rewrite — Plan 7: Cutover Implementation Plan

**Goal:** Everything the repository can provide for switching production from the legacy app to the rewrite. This plan covers issue #11. The switch itself is done by the owner, step by step, with explicit approval at each production step.

**Spec:** `docs/superpowers/specs/2026-12-08-else-rewrite-design.md` §12.1 (archive the legacy file untouched), §14 step 10, and §15 (server and domain are the owner's decision).

## Finding that shapes the plan

- Legacy production also runs `ghcr.io/theroisey/else:latest` (legacy `docker-compose.yml`, volume `roisey-else-data`).
- The rewrite's CI has pushed `latest` since #4, so a legacy `make update` or `docker compose pull` would now start the rewrite binary against the legacy configuration.
- The legacy image survives only as the image already present on the server.
- Step 0 of the runbook pins it: `docker tag` to `roisey-else-legacy:final`, then `docker save`, then point the legacy compose file at that tag. Rollback depends on this.

## Tasks

### Task 1: Immutable image tags
- **Files:** `.github/workflows/ci.yml`, `AGENTS.md`, `README.md`.
- **Change:** on a push to `main`, CI pushes `latest` plus `sha-<first 12 hex of the commit>`.
- **Effect:** production pins `ELSE_TAG` to a `sha-` tag. Rolling the rewrite back is a tag change.
- **Verification:** CI on `main` shows both tags pushed after merge, with the owner checking in GitHub Packages.

### Task 2: Cutover runbook
- **Files:** `docs/cutover.md`, linked from `README.md`.
- **Steps:**
  - 0: pin the legacy image;
  - 1: rehearse with `docs/import.md`;
  - 2: freeze, take the legacy checkpoint, stop, take a single-file `.backup` with a checksum, archive it;
  - 3: import into the new volume;
  - 4: environment variables (`PUBLIC_ORIGIN`, `ELSE_TAG`, SMTP mapped from the legacy names, `TRUST_PROXY`) and start;
  - 5: people (imported admins, placeholder emails replaced, client invites);
  - 6: post-cutover checklist against `import-report.md`;
  - rollback.
- **Commands:** the image entrypoint is `/else`, so `docker compose run … else import …` is used for one-off commands and `docker compose exec else /else …` inside a running container. The image is `scratch` (no shell), so the report is read through a throwaway `alpine` container.
- **Also fixed:** the same entrypoint mistake in `docs/import.md` (`run … else /else import` would have passed `/else` as an argument).

## Owner steps (not code)

- Decide the server, the domain and the `sha-` tag to run.
- Run the runbook. The dry run in step 1 is the rehearsal of every command against the real backup.
