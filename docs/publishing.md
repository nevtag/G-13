# Publishing G13 Control

The publication target is `nevtag/G-13`. The original `cavefish-dev/g13-driver`
repository remains credited as the source project. It is not the push target or
the support channel for this variant.

## Source snapshot

Include the application sources, assets, packaging files, documentation, lockfiles
and approved example profiles. Preserve the existing license and artwork notices.
Do not include `target/`, `dist/`, Finder metadata or profile-import recovery copies.
Local recovery copies remain in `import-backups/` and are ignored by Git.

## GitHub setup

- Create or select `nevtag/G-13` and use `git@github.com:nevtag/G-13.git` as origin.
- Enable private vulnerability reporting under the repository security settings
  before directing users to the reporting link in `SECURITY.md`.
- The release workflow runs on a main-branch change to `version.txt`, or manually.
  It builds Windows artifacts only. Review Actions settings before the first push:
  this trigger may publish a release as soon as the source is uploaded.
- The catalog-index workflow uses `github.token` with `contents: write`. Branch
  protection may reject its index commit; no upstream PAT or protection bypass is
  assumed.

## Release assets

The current packages are Windows **0.4.4** and Linux **0.4.4-1**. Keep the platform
versions explicit in release notes; both platforms now use application version 0.4.4.

For a manual release, upload the following existing files from `dist/`, keeping
their names and pairing every package with its checksum:

- `G-13-control-0.4.4-setup.exe`, its `.sha256`, and `build-info.json`
- `g13-control_0.4.4-1_amd64.deb`, its `.sha256`, and `linux-build-info.json`
- `g13-control-0.4.4-1-x86_64.pkg.tar.zst` and its `.sha256`

The Windows workflow also produces a versioned `G-13-control-<VERSION>-setup.exe`
and a portable ZIP, each with a checksum. The installer seeds clean defaults; the
ZIP includes the approved example configuration and profiles. Linux packages must
be uploaded separately. The README links to the repository's release list so that
both CI and locally built installers can be found under the same naming scheme.

Verify checksums against the files being uploaded and document which build and
hardware checks were actually performed. A source commit is not a new binary
build. Creating a local commit does not create a repository, upload assets or
publish a release; those are separate operations.
