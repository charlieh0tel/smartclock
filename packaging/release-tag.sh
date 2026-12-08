#!/bin/sh
# Tag main's merged "Release x.y.z" commit vx.y.z and push the tag:
#   packaging/release-tag.sh [x.y.z]
# The version is the newest entry of origin/main's changelog, which
# names the release while Cargo.toml already names the next patch
# (RELEASING.md, "Versions"); one given must be that version.  Refuses
# unless exactly one commit on origin/main is "Release x.y.z", vx.y.z
# is on neither this clone nor origin, that commit's Cargo.toml and
# changelog name x.y.z, and cargo audit passes on its Cargo.lock.  Run
# from the top of the tree; CARGO names cargo, if not on the path.
set -eu

remote=origin
branch=main
upstream=$remote/$branch
changelog=packaging/debian/changelog
cargo=${CARGO:-cargo}

refuse() {
    echo "release-tag: $*" >&2
    exit 2
}

# The upstream version of a changelog's newest entry: "1.0.3" from
# "smartclockmon (1.0.3-1) unstable; urgency=low".
newest_entry() {
    sed -n '1s/^[a-z0-9.+-]* (\([^-)]*\)-[^)]*).*/\1/p'
}

"$cargo" audit --version >/dev/null 2>&1 ||
    refuse "needs cargo-audit: cargo install cargo-audit --locked"

git fetch --no-recurse-submodules "$remote" "$branch"

logged=$(git show "$upstream:$changelog")
newest=$(printf '%s\n' "$logged" | newest_entry)
[ -n "$newest" ] || refuse "cannot read a version from $upstream's $changelog"
version=${1:-$newest}
echo "$version" | grep -Eq '^[0-9]+\.[0-9]+\.[0-9]+$' ||
    refuse "the version must be x.y.z, not $version"
[ "$version" = "$newest" ] ||
    refuse "$version is not $newest, the newest entry of $upstream's $changelog"
tag=v$version
subject="Release $version"

if git rev-parse -q --verify "refs/tags/$tag" >/dev/null; then
    refuse "$tag already exists in this clone"
fi
# ls-remote exits 2 when no ref matches, and otherwise nonzero only on
# failure to ask.
status=0
git ls-remote --exit-code --tags "$remote" "refs/tags/$tag" >/dev/null || status=$?
case $status in
    0) refuse "$tag already exists on $remote" ;;
    2) ;;
    *) refuse "cannot ask $remote for its tags" ;;
esac

log=$(git log --format='%H %s' "$upstream")
commits=$(printf '%s\n' "$log" | awk -v subject="$subject" \
    '{ hash = $1; sub(/^[^ ]* /, "") } $0 == subject { print hash }')
count=$(printf '%s' "$commits" | grep -c . || true)
[ "$count" -eq 1 ] ||
    refuse "$count commits on $upstream are \"$subject\", not one"
commit=$commits

manifest=$(git show "$commit:Cargo.toml")
named=$(printf '%s\n' "$manifest" | sed -n '0,/^version = "\(.*\)"/s//\1/p')
[ "$named" = "$version" ] ||
    refuse "$commit's Cargo.toml names $named, not $version"
released=$(git show "$commit:$changelog")
entry=$(printf '%s\n' "$released" | newest_entry)
[ "$entry" = "$version" ] ||
    refuse "$commit's $changelog's newest entry is $entry, not $version"

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
git show "$commit:Cargo.lock" >"$work/Cargo.lock"
"$cargo" audit --file "$work/Cargo.lock" ||
    refuse "cargo audit fails on $commit's Cargo.lock"

git tag -a "$tag" -m "$subject" "$commit"
if ! git merge-base --is-ancestor "$tag" "$upstream"; then
    git tag -d "$tag" >/dev/null
    refuse "$tag is not on $upstream; deleted it"
fi
if ! git push "$remote" "refs/tags/$tag"; then
    echo "release-tag: pushing $tag to $remote FAILED; it is tagged in this clone only." >&2
    echo "release-tag: push it with: git push $remote refs/tags/$tag" >&2
    exit 1
fi
echo "Tagged $commit $tag and pushed it to $remote."
