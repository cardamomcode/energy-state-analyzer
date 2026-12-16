# Status badge

A repository can show its energy state in its README:

```text
energy state | 96% clean
```

The number is the share of scanned files with **no medium or high findings**, rounded down. It does
not grow with the size of the repository, and it rises with each file that is fixed. The badge is
green from 95%, yellow from 80%, and orange below that.

## Set it up

Add `.github/workflows/energy-state-badge.yml`:

```yaml
name: Energy state badge
on:
  push:
    branches: [main]

jobs:
  badge:
    permissions:
      contents: write
    uses: cardamomcode/energy-state-analyzer/.github/workflows/badge.yml@v2.4.0
```

Then add the badge to the README, with your owner and repository:

```markdown
![Energy state](https://img.shields.io/endpoint?url=https://raw.githubusercontent.com/OWNER/REPO/badges/energy-state.json)
```

The badge appears after the first run.

| Input | Default | Meaning |
| --- | --- | --- |
| `path` | `.` | Paths to scan, space-separated |
| `label` | `energy state` | Text on the left side of the badge |
| `version` | `latest` | npm version of the analyzer |

Pass them under `with:`. Pin `version` if a new analyzer release should not move your number.

## What it does to the repository

The workflow force-pushes a single commit to a branch named `badges`, which replaces whatever that
branch held. Do not keep anything else there. It publishes only from the default branch.

## Limits

- The repository must be public, because shields.io reads the file without credentials.
- `.esaignore`, `esa-ignore`, and `.esaconfig.json` all change the number. It reports what the
  repository measures of itself and certifies nothing.
- A badge is easy to treat as a target. A finding is advice to review; see
  [Energy and Entropy](energy-and-entropy.md).
