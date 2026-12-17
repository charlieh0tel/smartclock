# Releasing

How a release is cut, and why its pieces are as they are.  What a
release ships and how to install it are in `README.md` and
`docs/running.md`.


## Versions

One version, the workspace's in `Cargo.toml`, names every crate, both
Debian packages and every binary's `--version`, which
`crates/smartclock/build.rs` stamps.

- **Release.**  `x.y.z`, built from a clean tree standing exactly on
  the tag `vx.y.z`, with `Cargo.toml` naming `x.y.z`.  `make deb` and
  the release workflow both package it as `x.y.z-1`, the revision
  cargo-deb gives when none is set.
- **Snapshot.**  Any other build:
  `x.y.z-0~git<commits>.g<sha>[+dirty]`.  Different code never shares
  a version, since dpkg treats reinstalling one as a no-op, and the `~`
  sorts it below `x.y.z-1`, so a package built locally never outranks
  the release apt would offer.
- **The next patch, at once.**  Were `Cargo.toml` still `x.y.z` after
  the release, every later snapshot would sort below `x.y.z-1`, and apt
  would offer to replace a newer development build with the older
  release.  So the release is followed straight away by "Open
  x.y.(z+1) for development", and between releases `Cargo.toml` names
  the version being prepared.  `make release` reads it from there,
  rather than from a second copy on the command line that nothing
  checks.
- **The packages' relations.**  `smartclockmon` depends on
  `smartclock-utils` of exactly its own version, and `smartclock-utils`
  breaks and replaces any older `smartclockmon` (why: `PLAN.md`,
  "systemd and packaging").  cargo-deb has no variable for the
  version, so both crates' `Cargo.toml` write it out as the release's,
  kept in step three ways: `make release` moves it with the workspace
  version; `make deb` retargets a snapshot's to the snapshot's own
  version (`packaging/retarget-deb.sh`), or two snapshots refuse each
  other; `crates/smartclockd/tests/packages.rs` fails if it and the
  workspace version part.

apt compares the package version and the changelog, so the two move in
one commit; done by hand, one is eventually forgotten and an upgrade
silently is not one.


## Cutting a release

`main` changes only through a pull request, merged by rebase once its
required checks pass; nobody bypasses this.  The branch need not be up
to date with `main`.  A rebase merge gives each commit a new id, so the tag
can only be made after the merge, on `main`'s own "Release x.y.z"
commit.

The tag's build audits the dependencies against the RustSec advisory
database, and an advisory against a locked crate blocks the release.
The pull request's required checks do not include that audit, so a
release could merge and still fail at the tag.  `make release` runs
`cargo audit` first and stops on an advisory before it changes a file,
so cargo-audit must be installed where a release is cut
(`cargo install cargo-audit --locked`).

1. Branch from the current `main` and run `make release`.  Write the
   changelog entry (below) when it opens `$EDITOR`.  It commits
   "Release x.y.z" and "Open x.y.(z+1) for development".

       git fetch origin
       git switch -c release-x.y.z origin/main
       make release

2. Check the release page's notes with `make release-notes`.

3. Push the branch, open a pull request carrying both commits, and
   merge it by rebase.  If `main` moves first, rebase the branch onto
   it.

4. Tag `main`'s "Release x.y.z" commit and push the tag:

       make release-tag

   It fetches `origin`, takes x.y.z from the newest entry of
   `origin/main`'s changelog (`VERSION=x.y.z` must name the same one),
   and refuses unless exactly one commit on `origin/main` is "Release
   x.y.z", `vx.y.z` exists neither locally nor on `origin`, that
   commit's `Cargo.toml` and changelog name x.y.z, and `cargo audit`
   passes on that commit's `Cargo.lock`.  It then makes the annotated
   tag, checks it is on `origin/main`, and pushes the tag alone
   (`packaging/release-tag.sh`; `make test-release-tag` proves its
   refusals against throwaway repositories, and CI runs it).


## The changelog entry

`packaging/debian/changelog`, newest first, is both packages'
changelog and the release page's notes.

- Each bullet says what a user sees change: the program, what it does
  now, and what it did before where that helps.  Not how the code
  changed.
- Wrapped as the entries before it are, continuation lines indented
  four spaces.
- The last bullet is the logs' schema: "The logs stay at schema N.",
  or that they move to a new one and what an older daemon does with
  such a log.  The schema is the one `migrate()` in
  `crates/smartclockd/src/db.rs` brings a log to.


## What the tag starts

Pushing `vx.y.z` runs `.github/workflows/release.yml`.  Its `deb` job
builds and tests both packages for amd64 and arm64, audits, and only
then creates the GitHub release with them; the other jobs follow it,
setting the notes from the changelog, attaching the unsupported
Windows zip, and starting the APT repository's rebuild.
