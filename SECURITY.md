# Security policy

## Reporting a vulnerability

Please report vulnerabilities privately through [GitHub Security Advisories](../../security/advisories/new) for this
repository. Don't open a public issue. We aim to acknowledge reports within five working days.

Include what you found, the steps to reproduce it, and the impact you expect. **Don't send us real data.** Use the built-in
sample or a file you made up. We'll keep you updated while we fix it and credit you in the advisory unless you'd rather
stay anonymous.

## What counts

Anything that breaks one of the two promises matters most:

- **Privacy:** a result that reveals more about one person than its level allows. Examples are noise that is too small, a
  value worked out from real rows without noise, or an attack that beats the published limit.
- **Nothing is uploaded:** any way for a page or the worker to send data out of the tab, or to leave it stored in the
  browser.

These are known, and not vulnerabilities: column names, column types, decimal places and anything marked as public aren't
protected, protection adds up over several versions of the same file, and a browser extension can read any page it has
access to.

## Supported versions

Only the `main` branch receives security fixes.
