#!/bin/sh
# Exercise packaging/release-tag.sh against throwaway repositories: each
# refusal it makes, the tag it pushes, and a push that fails.  Hermetic:
# a temp directory of its own holds a bare "origin" and a clone per case,
# and a stand-in for cargo answers `cargo audit`, so no network, no
# advisory database and no cargo-audit are needed.  Run from the top of
# the tree: `make test-release-tag`.
set -eu

script=$PWD/packaging/release-tag.sh
[ -f "$script" ] || { echo "run from the top of the tree" >&2; exit 2; }

# What release-tag.sh exits with when it refuses, and when a push fails.
refused=2
push_failed=1
# A Cargo.lock line the stand-in cargo audit fails on.
advisory='# advisory'
version=9.9.1

root=$(mktemp -d)
trap 'rm -rf "$root"' EXIT
# Nothing from the user's or system's git configuration.
GIT_CONFIG_GLOBAL=/dev/null
GIT_CONFIG_NOSYSTEM=1
export GIT_CONFIG_GLOBAL GIT_CONFIG_NOSYSTEM

# `cargo audit --version` succeeds; `cargo audit --file F` fails if F
# holds the advisory line.  Any other subcommand is an error.
audit_cargo=$root/cargo-audit
cat >"$audit_cargo" <<STUB
#!/bin/sh
[ "\$1" = audit ] || exit 64
case \${2:-} in
    --version) exit 0 ;;
    --file) ! grep -q '$advisory' "\$3" ;;
    *) exit 64 ;;
esac
STUB
chmod +x "$audit_cargo"
# A cargo without the audit subcommand.
no_audit_cargo=$root/cargo-no-audit
printf '#!/bin/sh\nexit 101\n' >"$no_audit_cargo"
chmod +x "$no_audit_cargo"

failures=0
cases=0

# A bare origin and a clone of it, in $root/$1, with the script.
fresh() {
    name=$1
    origin=$root/$name.git
    work=$root/$name
    git init -q --bare -b main "$origin"
    git init -q -b main "$work"
    cd "$work"
    git config user.name test
    git config user.email test@example.com
    git remote add origin "$origin"
    mkdir -p packaging/debian
    cp "$script" packaging/release-tag.sh
    echo 'name = "lock"' >Cargo.lock
}

setver() {
    printf '[workspace.package]\nversion = "%s"\n' "$1" >Cargo.toml
}

entry() {
    touch packaging/debian/changelog
    {
        printf 'smartclockmon (%s-1) unstable; urgency=low\n\n  * x\n\n' "$1"
        printf ' -- test <test@example.com>  Mon, 01 Jan 2024 00:00:00 +0000\n\n'
        cat packaging/debian/changelog
    } >packaging/debian/changelog.new
    mv packaging/debian/changelog.new packaging/debian/changelog
}

commit() {
    git add -A
    git commit -q --allow-empty -m "$1"
}

publish() {
    git push -q origin main
}

# The history a release leaves: an initial release, its Release commit,
# then Cargo.toml opened for the next patch; all on origin/main.
released() {
    setver 9.9.0
    entry 9.9.0
    commit Init
    setver "$version"
    entry "$version"
    commit "Release $version"
    setver 9.9.2
    commit "Open 9.9.2 for development"
    publish
}

# check NAME EXPECTED_EXIT PATTERN [ARGS...]: run the script in the
# current clone; its exit status and combined output must match.
check() {
    name=$1
    want=$2
    pattern=$3
    shift 3
    cases=$((cases + 1))
    status=0
    out=$(CARGO=${CARGO:-$audit_cargo} "$@" 2>&1) || status=$?
    if [ "$status" -eq "$want" ] && printf '%s\n' "$out" | grep -q -- "$pattern"; then
        echo "ok   $name"
    else
        failures=$((failures + 1))
        echo "FAIL $name: exit $status, wanted $want matching '$pattern'"
        printf '%s\n' "$out" | sed 's/^/     /'
    fi
}

run=./packaging/release-tag.sh
origin_tags() {
    git --git-dir="$origin" tag -l "v$version"
}

fresh success
released
check "success tags and pushes" 0 "Tagged .* v$version and pushed" "$run"
[ "$(git rev-parse "v$version^{commit}")" = "$(git rev-parse :/"^Release $version")" ] ||
    { echo "FAIL the tag is not on the Release commit"; failures=$((failures + 1)); }
[ "$(git cat-file -t "v$version")" = tag ] ||
    { echo "FAIL the tag is not annotated"; failures=$((failures + 1)); }
[ -n "$(origin_tags)" ] ||
    { echo "FAIL the tag did not reach origin"; failures=$((failures + 1)); }
check "tag exists locally" "$refused" "v$version already exists in this clone" "$run"

fresh given
released
check "version given matches" 0 "pushed" "$run" "$version"

fresh ahead
released
check "version ahead of the changelog" "$refused" "is not $version, the newest" "$run" 9.9.2
check "version malformed" "$refused" "must be x.y.z" "$run" 9.9
[ -z "$(git tag -l)" ] ||
    { echo "FAIL a refusal left a tag"; failures=$((failures + 1)); }

fresh noaudit
released
CARGO=$no_audit_cargo check "cargo-audit missing" "$refused" "needs cargo-audit" "$run"

fresh unmerged
setver 9.9.0
entry 9.9.0
commit Init
setver 9.9.2
commit "Open for development"
publish
entry "$version"
commit "Release $version"
check "Release commit not on origin/main" "$refused" "0 commits on origin/main are \"Release 9.9.0\"" "$run"

fresh norelease
setver 9.9.0
entry 9.9.0
commit Init
entry "$version"
setver 9.9.2
commit "Open for development"
publish
check "no Release commit" "$refused" "0 commits on origin/main are \"Release $version\"" "$run"

fresh two
released
commit "Release $version"
publish
check "two Release commits" "$refused" "2 commits on origin/main are \"Release $version\"" "$run"

fresh remotetag
released
git tag "v$version"
git push -q origin "refs/tags/v$version"
git tag -d "v$version" >/dev/null
check "tag exists on origin" "$refused" "v$version already exists on origin" "$run"

fresh manifest
setver 9.9.0
entry 9.9.0
commit Init
setver 9.9.3
entry "$version"
commit "Release $version"
setver 9.9.2
commit "Open 9.9.2 for development"
publish
check "Cargo.toml names another version" "$refused" "Cargo.toml names 9.9.3, not $version" "$run"

fresh changelog
setver 9.9.0
entry 9.9.0
commit Init
setver "$version"
commit "Release $version"
entry "$version"
setver 9.9.2
commit "Open 9.9.2 for development"
publish
check "changelog lacks the entry at the Release commit" "$refused" "newest entry is 9.9.0, not $version" "$run"

fresh audit
setver 9.9.0
entry 9.9.0
commit Init
setver "$version"
entry "$version"
echo "$advisory" >>Cargo.lock
commit "Release $version"
echo 'name = "lock"' >Cargo.lock
setver 9.9.2
commit "Open 9.9.2 for development"
publish
check "audit fails on the Release commit's lock" "$refused" "cargo audit fails" "$run"

fresh auditclean
released
echo "$advisory" >>Cargo.lock
check "audit reads the commit's lock, not the tree's" 0 "pushed" "$run"

fresh pushfail
released
printf '#!/bin/sh\necho rejected by test >&2\nexit 1\n' >"$origin/hooks/pre-receive"
chmod +x "$origin/hooks/pre-receive"
check "failed push prints the hand command" "$push_failed" "git push origin refs/tags/v$version" "$run"
[ -n "$(git tag -l "v$version")" ] ||
    { echo "FAIL a failed push dropped the local tag"; failures=$((failures + 1)); }
[ -z "$(origin_tags)" ] ||
    { echo "FAIL a failed push reached origin"; failures=$((failures + 1)); }

fresh nofetch
released
git remote set-url origin "$root/missing.git"
status=0
CARGO=$audit_cargo "$run" >/dev/null 2>&1 || status=$?
cases=$((cases + 1))
if [ "$status" -ne 0 ]; then echo "ok   fetch failure stops it"; else
    failures=$((failures + 1)); echo "FAIL fetch failure did not stop it"
fi

echo "$cases checks, $failures failed"
[ "$failures" -eq 0 ]
