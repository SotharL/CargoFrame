#!/usr/bin/env bash
# docs/third-party-licenses.md: the license of every crate CargoFrame ships with (cargo-about, from the
# crates' own sources), then the two JavaScript packages built into the windows. Run after a
# dependency changes, and before a release; the installers carry the file.
#   cargo install cargo-about --locked --features cli
#   scripts/licenses/third-party.sh
set -euo pipefail
cd "$(dirname "$0")/../.."
out=docs/third-party-licenses.md
cargo about generate --fail -c scripts/licenses/about.toml scripts/licenses/about.hbs -o "$out"
for pkg in svelte @tauri-apps/api; do
  dir="ui/node_modules/$pkg"
  version=$(node -p "require('./$dir/package.json').version")
  license=$(node -p "require('./$dir/package.json').license")
  file=$(ls "$dir"/LICENSE* 2>/dev/null | head -n1)
  {
    printf '\n## %s %s (%s), in the windows\n\n```\n' "$pkg" "$version" "$license"
    cat "$file"
    printf '\n```\n'
  } >> "$out"
done
# whisper.cpp and ggml are C and C++ built into the program by whisper-rs-sys (typing by voice)
sys=$(cargo metadata --format-version 1 | node -e 'const m=JSON.parse(require("fs").readFileSync(0,"utf8"));console.log(require("path").dirname(m.packages.find((p)=>p.name==="whisper-rs-sys").manifest_path))')
{
  printf '\n## whisper.cpp and ggml (MIT), built into the program for typing by voice\n\n```\n'
  cat "$sys/whisper.cpp/LICENSE"
  printf '\n```\n'
} >> "$out"
echo "wrote $out ($(wc -c < "$out") bytes)"
