#!/usr/bin/env bash
# Publish the exact archive from the inspector build or the standalone release kit.
set -euo pipefail

[[ $# -le 1 ]] || { echo "Usage: $0 [--dry-run|--verify]" >&2; exit 2; }
case "${1:-}" in
  ""|--dry-run|--verify) ;;
  --ci) [[ ${GITHUB_ACTIONS:-} == true && ${GITHUB_REF_TYPE:-} == tag ]] || exit 2 ;;
  *) echo "Usage: $0 [--dry-run|--verify]" >&2; exit 2 ;;
esac
here=$(cd "$(dirname "$0")" && pwd)
name=@diometra/inspector
if [[ $here == */tools && -f "$here/../inspector/package.json" ]]; then
  cd "$here/../target"
else
  cd "$here"
fi
shopt -s nullglob
archives=(diometra-inspector-*.tgz)
if [[ ${#archives[@]} != 1 ]]; then
  echo "Expected exactly one diometra-inspector-*.tgz archive" >&2
  exit 1
fi
archive=${archives[0]}
version=${archive#diometra-inspector-}
version=${version%.tgz}
[[ $version =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || exit 1
if [[ ${1:-} == --ci && $GITHUB_REF_NAME != "inspector-v$version" ]]; then
  echo "The release tag does not match the archive" >&2
  exit 1
fi
registry=https://registry.npmjs.org/
if [[ -f "$archive.sha256" ]]; then
  shasum -a 256 -c "$archive.sha256"
fi
tar -xOf "$archive" package/package.json | node -e '
  const p = JSON.parse(require("node:fs").readFileSync(0, "utf8"))
  if (p.name !== process.argv[1] || p.version !== process.argv[2] || p.private ||
      p.publishConfig?.registry || p.publishConfig?.access !== "public") {
    throw new Error("Unexpected package identity or publish configuration")
  }' "$name" "$version"

# The publishing client owns login and second-factor prompts throughout.
export npm_config_registry=$registry
publish=(npm publish "./$archive" --ignore-scripts --access public --tag latest --registry="$registry")
if [[ ${1:-} == --dry-run ]]; then
  # A publish dry run can reject a version that is already in the local npm cache.
  npm pack "./$archive" --dry-run --offline --ignore-scripts
  exit
fi
check_registry() {
  node - "$archive" "$version" "$1" <<'JS'
const {readFileSync} = require('node:fs')
const {createHash} = require('node:crypto')
const [file, version, phase] = process.argv.slice(2)
const hash = 'sha512-' + createHash('sha512').update(readFileSync(file)).digest('base64')
async function check() {
  const response = await fetch('https://registry.npmjs.org/@diometra%2finspector', {
    headers: {'cache-control':'no-cache'}, signal:AbortSignal.timeout(15000)
  })
  if (!response.ok && response.status !== 404) throw Error('Registry HTTP ' + response.status)
  const data = response.ok ? await response.json() : {}
  const published = data.versions?.[version]
  if (!published) {
    if (phase === 'before') {
      const latest = data['dist-tags']?.latest
      if (latest) {
        if (!/^\d+\.\d+\.\d+$/.test(latest)) throw Error('Check the existing latest tag before publishing.')
        const next = version.split('.').map(Number)
        const old = latest.split('.').map(Number)
        const i = next.findIndex((part,i)=>part !== old[i])
        if (i < 0 || next[i] < old[i]) throw Error('Refusing to move latest backwards.')
      }
      return 'new'
    }
    return 'pending'
  }
  if (published.dist.integrity !== hash) throw Error('This version already contains a different archive.')
  if (data['dist-tags']?.latest !== version) throw Error('Archive verified, but latest points elsewhere.')
  return 'verified'
}
;(async () => {
  for (let i=0; i<6; i++) {
    const status = await check()
    if (status !== 'pending') return console.log(status)
    await new Promise(resolve=>setTimeout(resolve,3000))
  }
  throw Error('Registry has not confirmed publication yet. Rerun to verify.')
})().catch(err=>{console.error(err.message); process.exitCode=1})
JS
}
if [[ ${1:-} == --verify ]]; then
  check_registry after
  echo "Verified $name@$version against the public npm registry"
  exit
fi
state=$(check_registry before)
if [[ "$state" == new ]]; then
  if [[ ${1:-} == --ci ]]; then
    [[ "$version" != 0.2.0 ]] || { echo "The bootstrap release already exists" >&2; exit 1; }
    publish+=(--provenance)
  else
    if ! npm whoami --registry="$registry" >/dev/null 2>&1; then
      npm login --auth-type=web --registry="$registry"
    fi
    npm whoami --registry="$registry"
  fi
  "${publish[@]}"
  check_registry after
fi
echo "Verified $name@$version (latest) and SHA-512 at https://www.npmjs.com/package/$name"
