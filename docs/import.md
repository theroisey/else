# Importing the legacy database

`else import` copies the legacy Else SQLite database into a new, empty Else data
directory and checks the result (spec §12). It reads the legacy file read-only and never
changes it. Keep that file untouched as the archive.

## 1. Make a clean copy of the backup

The import opens the legacy file as immutable, which ignores a `-wal` file. If a
`-wal` file with data sits next to the backup, the import refuses with `source_has_wal`. A
hot `-journal` file gets the same treatment, with `source_has_journal`.
Make a single-file copy first:

```sh
sqlite3 legacy.db ".backup legacy-clean.db"
```

Never copy customer data into the repository, an issue, a log or CI.

## 2. Dry run into a scratch directory

Mount `legacy-clean.db` read-only into a one-off container and import into a scratch
directory. The image's entrypoint is `/else`, so the command starts with `import`:

```sh
docker compose run --rm -v "$PWD/legacy-clean.db":/legacy/legacy-clean.db:ro \
  else import --from /legacy/legacy-clean.db --data /data/import-try-1
```

The command prints counts and the report path only. Exit codes:

| Code | Meaning |
|---|---|
| 0 | Clean report. Listed exceptions may still need a decision (below). |
| 1 | At least one check differs. Do not go live. |
| 2 | Refused or rolled back (usage, `source_has_wal`, `source_has_journal`, `target_not_empty`, an invariant). Nothing was imported. |

The target must be empty, so a second run needs a new `--data` directory. Delete the
scratch directories when you are done; they contain customer data.

## 3. Read `import-report.md`

The report sits in the `--data` directory. It also goes, row by row, into the
`import_log` table.

- **Differences:** every failing check. These must be empty before going live.
- **Partner exceptions:** known differences between the legacy partner position and
  the new balance. Each one is already added to the check, so the check itself passes.
  Each line still needs a decision with the owner:
  - `contractual`: the legacy contractual allocation has no equivalent. The new system
    shares by payments received. A partner move can settle the amount shown.
  - `unknown collector`: a legacy payment on a partner service with no recorded
    collector. It is counted as paid to Roisey. If the partner collected it, record a
    `roisey_to_partner` move of that amount.
- **Expense exceptions:** partially paid expenses. They are imported as unpaid, and the
  paid part is shown here.
- **Catch-up billing on first start:**
  - Legacy billing was manual, so an active monthly service can be months behind.
  - On first start, the new system bills every listed month, each due on the 1st and
    already overdue.
  - Pause any service that should not be billed this way before you start the app.
- **Placeholder emails:** legacy partners had no email address. Under Users, use
  "Change email" on each invited partner before they sign in.
- **Client contacts:** legacy contacts are not imported. Invite the ones who need
  access as client users.
- **Due date filled, Unknown collector, Cancelled expenses, Expenses not fully paid,
  Skipped, Assignee filled:** what the import changed or left out, one line each.
- **Check sections:**
  - client totals per currency;
  - net paid per charge;
  - partner balances;
  - expense totals;
  - request, item and file counts;
  - each file's sha256.

## 4. The real import

When a dry run is clean and every exception has a decision:

1. Stop the stack and start from an empty `/data`. Do not run `create-admin` first,
   because legacy staff are imported as admins and sign in with an email code.
2. Run the import with `--data /data`.
3. Run `docker compose up -d`.

Monthly services continue from the month after their last legacy period. A one-time
service that was never billed in legacy is billed on its start date. Paused and ended
services do not bill.
