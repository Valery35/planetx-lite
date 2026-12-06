# Return success for a complete public release, 3 for a missing release.
# Other errors must stop publication.
set -euo pipefail
tag=${1:?release tag}
[[ $tag =~ ^v[0-9]+\.[0-9]+\.[0-9]+$ ]]
dir=$(mktemp -d)
trap 'rm -rf "$dir"' EXIT
status=$(curl --silent --show-error --retry 3 -o "$dir/release" -w '%{http_code}' \
  -H "Authorization: Bearer $GH_TOKEN" \
  "$GITHUB_API_URL/repos/$GITHUB_REPOSITORY/releases/tags/$tag")
case "$status" in
  200) ;;
  404) exit 3 ;;
  *) echo "Release lookup returned HTTP $status" >&2; exit 1 ;;
esac
jq -e --arg tag "$tag" '.tag_name == $tag and (.draft | not)' "$dir/release" >/dev/null
prefix="PlanetX-Lite-${tag#v}-"
for suffix in linux-x86_64.AppImage linux-x86_64.tar.gz macos-aarch64.dmg \
  macos-x86_64.dmg web.zip windows-x86_64-portable.zip windows-x86_64-setup.exe; do
  name="$prefix$suffix"
  hash=$(jq -er --arg name "$name" '.assets[] | select(.name == $name and
    .state == "uploaded" and .size > 0) | .digest | select(test("^sha256:[0-9a-f]{64}$"))' "$dir/release")
  echo "${hash#sha256:}  $name"
done > "$dir/expected"
gh release download "$tag" --repo "$GITHUB_REPOSITORY" -p SHA256SUMS -D "$dir"
LC_ALL=C sort "$dir/expected" -o "$dir/expected"
LC_ALL=C sort "$dir/SHA256SUMS" > "$dir/actual"
diff -u "$dir/expected" "$dir/actual"
echo "$tag is published. All seven package digests match SHA256SUMS."
