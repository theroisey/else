# Security policy

## Reporting a vulnerability

Please report security problems privately. Do not open a public issue, pull request or discussion.

Use GitHub's private reporting: open the repository's **Security** tab and choose **Report a vulnerability**. Only the maintainers can see the report.

Please include:

- what is affected (an endpoint, a screen or a file);
- steps to reproduce, or a minimal proof of concept;
- the impact you expect, for example which role could read or change data it should not.

Please do not:

- access, change or delete data that is not yours;
- test against a production installation you do not operate;
- run denial-of-service, spam or social-engineering tests.

We confirm reports when we read them and keep you informed until a fix is released. We credit reporters who want credit.

## Supported versions

Only the latest commit on `main` and the images built from it are supported. Older images do not receive fixes.

## Scope

In scope:

- authentication: one-time email codes and sessions;
- role and visibility boundaries between administrators, partners and clients;
- money records and file uploads.

Out of scope:

- findings that need an already compromised server or administrator account;
- missing hardening on a third-party proxy in front of an installation.
