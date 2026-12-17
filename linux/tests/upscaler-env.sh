#!/usr/bin/env bash
# linux/run.sh leaves the upscaler and its mode to settings.ini and F10: it
# exports FERVOR_UPSCALER and FERVOR_UPSCALER_SCALE only when the user set them.
# Run: linux/tests/upscaler-env.sh   (exit status 0 when every case passes)
set -euo pipefail

linux_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd -P)"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

mkdir -p "$tmp/package/linux" "$tmp/package/bin" "$tmp/proton" "$tmp/dlss" "$tmp/fsr"
cp "$linux_dir/run.sh" "$linux_dir/common.sh" "$tmp/package/linux/"
touch "$tmp/package/bin/fervor-engine.exe" "$tmp/game.exe" "$tmp/proton/proton" \
  "$tmp/dlss/nvngx_dlss.dll" "$tmp/fsr/amd_fidelityfx_loader_dx12.dll"

print_env() {
  local vendor="$1" config="$2"
  env -i PATH="$PATH" HOME="$tmp" FERVOR_LINUX_CONFIG="$config" \
    PROTONPATH="$tmp/proton" FERVOR_LINUX_DLSS_DIR="$tmp/dlss" \
    FERVOR_FSR_PATH="Z:${tmp//\//\\}\\fsr" FERVOR_PRELOAD_THREADS=1 \
    bash "$tmp/package/linux/run.sh" --print-env --gpu "$vendor" "$tmp/game.exe"
}

assert_value() {
  local output="$1" key="$2" expected="$3" actual
  if ! actual="$(grep -m1 "^$key:" <<<"$output")"; then
    printf 'Missing %s in --print-env output\n' "$key" >&2
    exit 1
  fi
  actual="${actual#*:}"
  actual="${actual#"${actual%%[![:space:]]*}"}"
  if [[ "$actual" != "$expected" ]]; then
    printf 'Expected %s=%q, got %q\n' "$key" "$expected" "$actual" >&2
    exit 1
  fi
}

printf 'FERVOR_UPSCALER=off\nFERVOR_UPSCALER_SCALE=quality\n' > "$tmp/linux.env"
for vendor in nvidia amd; do
  defaults="$(print_env "$vendor" /dev/null)"
  assert_value "$defaults" GPU\ vendor "$vendor"
  assert_value "$defaults" FERVOR_UPSCALER ''
  assert_value "$defaults" FERVOR_UPSCALER_SCALE ''
  if [[ "$vendor" == nvidia ]]; then
    assert_value "$defaults" FERVOR_DLSS_PATH "Z:${tmp//\//\\}\\dlss"
  fi

  explicit="$(print_env "$vendor" "$tmp/linux.env")"
  assert_value "$explicit" FERVOR_UPSCALER off
  assert_value "$explicit" FERVOR_UPSCALER_SCALE quality
done
printf 'Upscaler launcher environment checks passed (NVIDIA and AMD).\n'
