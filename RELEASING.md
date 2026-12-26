# Releasing

This project uses [EasyBuild.ShipIt](https://github.com/easybuild-org/EasyBuild.ShipIt)
for release automation and [Conventional Commits](https://www.conventionalcommits.org/)
for versioning.

## Commit conventions

PR titles must follow the conventional commit format (enforced by CI):

| Prefix      | Version bump | Example                            |
| ----------- | ------------ | ---------------------------------- |
| `feat:`     | minor        | `feat: add PHP support`            |
| `fix:`      | patch        | `fix: correct nesting depth count` |
| `feat!:`    | major        | `feat!: rename config namespace`   |
| `chore:`    | patch        | `chore: update dependencies`       |
| `docs:`     | patch        | `docs: update README`              |
| `refactor:` | patch        | `refactor: simplify detector walk` |

Other valid prefixes: `test`, `perf`, `ci`, `build`, `style`, `revert`.

## Creating a release

Releases are driven entirely by CI — there's nothing to run locally:

1. Merge PRs to `main` with conventional-commit titles.
2. On every push to `main`, ShipIt analyzes commits since the last release and
   opens/updates a `chore: release energy-state-analyzer@<version>` PR that bumps
   `package.json`'s version (via `npm version`), the `toolVersion` constant in
   `src/Core/ReportSarif.fs`, the workspace version in `Cargo.toml`, the default `version`
   in `action.yml` and the action tag in the `README.md` example (via regex updaters),
   refreshes `Cargo.lock` (via `cargo update --workspace`), and updates `CHANGELOG.md`.
   Configure additional updaters in `CHANGELOG.md`'s frontmatter, not by hand-editing
   version literals.
3. Merging that PR triggers the release job, which packages the extension once
   and publishes that VSIX to the VS Code Marketplace (`vsce publish`) and to
   [Open VSX](https://open-vsx.org/extension/cardamom-code/energy-state-analyzer)
   (`ovsx publish`), then creates the GitHub release as a draft. The draft has no
   tag yet.
4. A second job then builds the native analyzer (`esa`) for six platforms
   (`.github/workflows/native-binaries.yml`) and attaches one archive per platform,
   each with a `.sha256` file, to that draft: `esa-<rust target>.tar.gz`, or
   `.zip` for Windows. A platform that fails does not undo the release; re-run the
   failed job and it attaches what is missing.
5. A third job publishes to npm (`npm/publish-packages.sh`): first one package per
   platform holding the native analyzer (`energy-state-analyzer-<os>-<cpu>`), then
   the main package with those six as optional dependencies, so the headless CLI is
   installable via `npx energy-state-analyzer`. A version already published is
   skipped, so the job can be re-run.
6. A last job pushes the tag `v<version>` and publishes the draft, once npm has the
   main package at that version. The action (`action.yml`) runs the npm package of
   its own version, so the tag must not exist before the package does. If npm does
   not have the version, the job fails and the release stays a draft: re-run the npm
   job, then this one.

To preview what the next release PR would contain without pushing anything,
run `just shipit` locally (requires `dotnet tool restore` once, and a `GH_TOKEN`
env var with repo access).

## Native npm packages

The main package's command (`npm/cli.js`) runs the native analyzer when the package
for the machine's platform is installed, and otherwise the same analyzer built as
WebAssembly (`npm/esa.wasm`, run by `npm/wasm.js`), which `prepublishOnly` builds
into the main package. npm installs a platform package only where its `os`, `cpu`
and `libc` fit, and carries on when one cannot be fetched.

npm's trusted publishing works only for a package that already exists, so each of
the six platform packages needs one manual publish. Until then the npm job
publishes the main package, fails, and names the packages it could not publish;
installs fall back to the WebAssembly build. To do the first publish, after a
release whose native archives are attached:

```sh
VERSION="$(node -p "require('./package.json').version")"   # on that release's commit
gh release download "v$VERSION" --pattern 'esa-*' --dir /tmp/esa-archives
node npm/build-packages.mjs /tmp/esa-archives /tmp/esa-packages
for package in /tmp/esa-packages/*/; do (cd "$package" && npm publish); done
```

Then, for each of the six packages, register the trusted publisher at npmjs.com →
the package → Settings → Trusted publishing, with the same values as the main
package (below). From the next release on, CI publishes all seven.

The optional dependencies are added to `package.json` on the release runner
(`node npm/build-packages.mjs --add-dependencies`) and are never committed:
`npm ci` in this repository would otherwise need platform packages of a version
not yet released. `npm/check-packages.sh` installs the packages as a user would
and checks the command; CI runs it when `npm/` changes.

## Prerequisites

- `VSCE_PAT` repository secret (a Marketplace "Manage" PAT — see the publisher
  setup steps in this repo's history/README).
- Open VSX publishing uses trusted publishing (OIDC), so there is no `OVSX_PAT`
  secret. The trusted publisher is registered at open-vsx.org → Settings →
  Trusted Publishers for the extension `cardamom-code/energy-state-analyzer`:
  GitHub repository `cardamomcode/energy-state-analyzer`, workflow `publish.yml`.
  Renaming the workflow file or moving the repository breaks the match until the
  registration is updated. The namespace uses the same ID as the Marketplace
  publisher so the extension ID is `cardamom-code.energy-state-analyzer` on both
  registries.
- npm publishing uses [Trusted Publishing](https://docs.npmjs.com/trusted-publishers)
  (OIDC) instead of a long-lived token — no `NPM_TOKEN` secret needed. Since the
  package doesn't exist on npm yet, the very first publish has to be done manually
  once (`npm publish` from a machine logged into the target npm account), then
  configure a trusted publisher at npmjs.com → Packages → energy-state-analyzer →
  Settings → Trusted publishing: org/user `cardamomcode`, repo
  `energy-state-analyzer`, workflow filename `publish.yml`, allowed action
  `npm publish`. After that, CI publishes with no credentials at all — the
  `release` job's `id-token: write` permission handles the OIDC exchange for
  both npm and Open VSX.
- `GITHUB_TOKEN` (provided automatically in Actions) or `gh` CLI authenticated
  locally (for ShipIt to open/update the release PR).
