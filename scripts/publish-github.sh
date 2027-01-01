#!/usr/bin/env bash
set -euo pipefail

tag="${GITHUB_REF_NAME:?}"
case "${CHANNEL:?}" in
  stable) flags=(--latest) ;;
  beta) flags=(--prerelease --latest=false) ;;
  *) exit 1 ;;
esac
files=(release/GVMP-Launcher.exe release/GVMP-Launcher.exe.sig release/latest.json release/SHA256SUMS
       LICENSE THIRD_PARTY.md licenses/OFL-Inter.txt licenses/OFL-Jost.txt)

if draft=$(gh release view "$tag" --json isDraft --jq .isDraft); then
  [[ "$draft" == true ]] || { echo "Release already published" >&2; exit 1; }
else
  notes=(--generate-notes)
  if [[ "$tag" == v1.0.0 ]]; then
    notes=(--notes-file .github/release-notes.md)
  fi
  gh release create "$tag" --verify-tag --draft --title "GVMP Launcher $tag" "${notes[@]}"
fi

existing=$(gh release view "$tag" --json assets --jq '.assets[].name')
missing=()
for file in "${files[@]}"; do
  if ! grep -Fxq "${file##*/}" <<< "$existing"; then
    missing+=("$file")
  fi
done
if (( ${#missing[@]} )); then
  gh release upload "$tag" "${missing[@]}"
fi

download=$(mktemp -d)
gh release download "$tag" --dir "$download"
[[ $(find "$download" -type f | wc -l) == "${#files[@]}" ]]
for file in "${files[@]}"; do
  cmp "$file" "$download/${file##*/}"
done
gh release edit "$tag" --draft=false "${flags[@]}"
