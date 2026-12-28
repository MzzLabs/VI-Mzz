#!/usr/bin/env bash
set -euo pipefail
if (( $# < 2 || $# > 3 )); then
    echo "usage: $0 <v3_sha256> <zen_sha256> [v06_repo_dir]" >&2
    exit 2
fi
v3=${1,,}
zen=${2,,}
if [[ ! $v3 =~ ^[0-9a-f]{64}$ || ! $zen =~ ^[0-9a-f]{64}$ || $v3 == "$zen" ]]; then
    echo "expected two distinct SHA-256 digests" >&2
    exit 2
fi
for pin in "$v3" "$zen"; do
    if [[ ${pin:0:32} == "${pin:32}" || $pin == 7c6bf835* ||
          $pin == 094921417f679426b3791a6845ee9cfd1bc03b96135c89d5b0044989e8b3378f ||
          $pin == 12a2bdac0b00656b271a5e27552d856ffcc90ae08cb0a4d1afa8aa5227f99196 ]]; then
        echo "dummy, pgogen or placeholder digest refused" >&2
        exit 2
    fi
done
base=$(realpath "$(dirname "$0")/..")
repo=$(realpath "${3:-$base/../wt-v060-launch}")
official=$(realpath -m "$base/../staged")/larp-launcher-v060-bundle
out=$(realpath -m "${LARP_BUNDLE_DIR:-$official}")
if [[ $out != "$official" && ! $out =~ ^/tmp/larp-v06-[a-zA-Z0-9._-]+$ ]]; then
    echo "use the v060 bundle or a dedicated /tmp/larp-v06-* directory" >&2
    exit 2
fi
if [[ $out == "$official" && -z ${LARP_V06_ROOT:-} ]]; then
    echo "Official cuts require LARP_V06_ROOT for verified runtime tests" >&2
    exit 2
fi
cd "$base"
if [[ -n ${LARP_BUILD_ENV:-} ]]; then source "$LARP_BUILD_ENV"; fi
export PATH="$PATH:/tmp/larp-ps/opt/microsoft/powershell/7"
unset LARP_RELEASE_KEY_HEX RUSTFLAGS CARGO_ENCODED_RUSTFLAGS CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_RUSTFLAGS
build_home=$(realpath "$HOME")
export CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_RUSTFLAGS="-C target-feature=+crt-static --remap-path-prefix=$build_home=/src --remap-path-prefix=${CARGO_HOME:-$build_home/.cargo}=/cargo --remap-path-prefix=${RUSTUP_HOME:-$build_home/.rustup}=/rustup"
exec 9> "$(git rev-parse --git-path launcher-cut.lock)"
flock -n 9 || { echo "bundle cut in progress" >&2; exit 1; }
pins=crates/larp-settings/src/legacy.rs
untracked=$(git status --porcelain --untracked-files=normal)
[[ -z $untracked ]] || { echo "clean launcher tree required" >&2; exit 1; }
commit=$(git rev-parse HEAD)
python3 - compat/v0.6 <<'SIG'
import sys
from pathlib import Path
from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PublicKey
d = Path(sys.argv[1])
key = Ed25519PublicKey.from_public_bytes(d.joinpath("fixture.pub").read_bytes())
key.verify(d.joinpath("index.sig").read_bytes(), d.joinpath("index.sha256").read_bytes())
SIG
reference=$(jq -er .commit compat/v0.6/manifest.json)
rc_base=0ef0ff1efede9c27187a24cf0b492730569d99c7
frontier_tree=8dfa91f853ee0835752af8f28897b4082865c172
verify_frontier() {
    local changes
    engine=$(git -C "$repo" rev-parse HEAD) || exit 2
    changes=$(git --no-optional-locks -C "$repo" status --porcelain --untracked-files=normal) || exit 2
    [[ -z $changes ]] &&
        git -C "$repo" merge-base --is-ancestor "$rc_base" "$engine" &&
        [[ $(git -C "$repo" rev-parse HEAD:packaging/frontier-launcher) == "$frontier_tree" ]] &&
        [[ $(git -C "$repo" rev-parse HEAD) == "$engine" ]] ||
        { echo "expected a clean RC descending from $rc_base with Frontier tree $frontier_tree" >&2; exit 2; }
}
verify_frontier
for pin in "$v3" "$zen"; do
    case "$pin" in
        a2ac5f528c215bc09b5ca5be297043aecc18b9122e9261f417adc769c9e42c0e|\
        639678f44b0b7f5009b34806d3387eda233623d373d937fe8b0b7e63b60f0702|\
        c820199c49fef9ed08e25fe13ba059b2c8ca530a64b122c42f35b8de065a9b39|\
        5678e6303389433f93dc0984459652897f10c933d50bd7736e175b5e63e21bcd|\
        a622055860d8cef5c9a7f67ddec1d8e9bd803d996b0d5ed9393492685196ed48|\
        f88f7736e34e5487a394c3a66a1114e6cbf28d7cc3539980de20fda6d698d169)
            echo "earlier release digest refused" >&2
            exit 2
            ;;
    esac
done
plan=compat/v0.6/launch-plan.json
frontier="$repo/packaging/frontier-launcher"
(cd compat/v0.6 && sha256sum -c index.sha256)
jq -r '.sources|to_entries[]|"\(.value)  \(.key)"' "$plan" | (cd "$frontier/bin" && sha256sum -c -)
jq -r '.[]|"\(.sha256)  \(.source)"' compat/v0.6/quality.json | (cd "$frontier/bin/presets/launcher" && sha256sum -c -)
python3 - "$frontier/options.ini" "$plan" <<'PY'
import json, re, sys
from pathlib import Path
shipped = dict(re.findall(r"^(\w+)\s*=\s*(.+)$", Path(sys.argv[1]).read_text(), re.M))
if shipped != json.loads(Path(sys.argv[2]).read_bytes())["shipped"]:
    sys.exit("Frontier options changed")
PY
grep -q -- 'target-feature=+crt-static' .cargo/config.toml
tmp=$(mktemp -d)
export CARGO_TARGET_DIR="$tmp/target"
unset CARGO_BUILD_BUILD_DIR
cp "$pins" "$tmp/original"
cleanup() {
    if [[ -n ${oracle:-} ]]; then
        kill "$oracle" 2>/dev/null || true
        wait "$oracle" 2>/dev/null || true
    fi
    if [[ -n ${tests:-} ]]; then wait "$tests" || true; fi
    if [[ -f $tmp/proposed ]] && cmp -s "$tmp/proposed" "$pins" && [[ $out != "$official" || ! -f $tmp/published ]]; then
        cmp -s "$tmp/original" "$pins" || cp "$tmp/original" "$pins"
    fi
    rm -rf "$tmp"
}
trap cleanup EXIT
sed -E "s/^(pub const V06_V3: .* = )\"[0-9a-f]{64}\";/\\1\"$v3\";/" "$pins" > "$tmp/proposed"
sed -Ei "s/^(pub const V06_ZEN: .* = )\"[0-9a-f]{64}\";/\\1\"$zen\";/" "$tmp/proposed"
grep -Fqx "pub const V06_V3: &str = \"$v3\";" "$tmp/proposed"
grep -Fqx "pub const V06_ZEN: &str = \"$zen\";" "$tmp/proposed"
cmp -s "$tmp/proposed" "$pins" || cp "$tmp/proposed" "$pins"
pwsh -NoProfile -File tools/frontier-v06.ps1 "$repo" "$tmp/live.json" >"$tmp/oracle.log" &
oracle=$!
test_args=()
if [[ -n ${LARP_V06_ROOT:-} ]]; then test_args+=(--include-ignored); fi
cargo test --release --locked --no-fail-fast -- "${test_args[@]}" &
tests=$!
cargo fmt --all --check
cargo xwin build --release --locked --target x86_64-pc-windows-msvc -p larp-launcher
wait "$tests"
unset tests
wait "$oracle" || { cat "$tmp/oracle.log"; exit 1; }
unset oracle
grep 'PASS Frontier ignores' "$tmp/oracle.log"
cmp "$tmp/live.json" compat/v0.6/parity.json
echo "Live Frontier parity passed"
cmp "$tmp/proposed" "$pins"
verify_frontier
mkdir -p "$(dirname "$out")"
candidate=$(mktemp -d "$out.new.XXXXXXXX")
cp "$CARGO_TARGET_DIR"/x86_64-pc-windows-msvc/release/larp-launcher.exe "$candidate/"
python3 - "$candidate/README-SNIPPET.txt" <<'SNIPPET'
import sys
from pathlib import Path
snippet = Path(sys.argv[1])
lines = """- **Compatibility Launcher (experimental GUI):** Double-click `larp-launcher.exe` for the Xbox Series (GDK) compatibility runtime settings UI, 5 quality presets, Skodar/Streamline conflict guard with Auto-Fix, built-in Dusk artwork, and 1-click direct-launch Steam shortcut (`--play`).
- Keep `launcher.cmd` in place — you can use `launcher.cmd` at any time as an instant fallback.
- Use **Help & Tools -> Create problem report** to generate a local privacy-checked ZIP if you need help.
"""
snippet.write_bytes(lines.replace("\n", "\r\n").encode())
data = snippet.read_bytes()
if data.splitlines(keepends=True) != [line + b"\r\n" for line in data.splitlines()]:
    sys.exit("README requires CRLF")
for needle in {"/home/", "/root/", str(Path.home())}:
    if any(needle.encode(codec) in data for codec in ("ascii", "utf-16le")):
        sys.exit("README build path leak")
SNIPPET
python3 tools/check-v06-pe.py "$candidate/larp-launcher.exe" | tee "$candidate/EVEX-CHECK.txt"
printf 'Frontier reference: %s\nRC: %s\n' "$reference" "$engine" >> "$candidate/EVEX-CHECK.txt"
printf 'HEAD: %s\nlaunch_ps1_sha256: %s\n' "$commit" "$(jq -r '.sources["launch.ps1"]' "$plan")" >> "$candidate/EVEX-CHECK.txt"
printf 'v0.6 v3: %s\nv0.6 zen: %s\n' "$v3" "$zen" >> "$candidate/EVEX-CHECK.txt"
(cd "$candidate" && sha256sum larp-launcher.exe README-SNIPPET.txt EVEX-CHECK.txt > SHA256SUMS.txt && sha256sum -c SHA256SUMS.txt)
chmod 755 "$candidate"
if [[ -d $out ]]; then
    mv -T --exchange "$candidate" "$out"
    echo "Previous bundle retained at $candidate"
else
    mv -T "$candidate" "$out"
fi
touch "$tmp/published"
echo "Bundle ready at $out in ${SECONDS}s"
