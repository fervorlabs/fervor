#!/usr/bin/env bash
# Exercise the package entry point with a stand-in for umu-run.
set -euo pipefail

linux_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd -P)"
work="$(mktemp -d)"
prefix="$(mktemp -d /tmp/fervor-zip-prefix.XXXXXX)"
trap 'rm -rf "$work" "$prefix"' EXIT
package="$work/test package"
mkdir -p "$package/linux" "$package/bin" "$work/proton" "$work/helpers" "$work/session logs"
cp "$linux_dir/"{common,run}.sh "$package/linux/"
touch "$package/bin/fervor-engine.exe" "$work/proton/proton"
cat > "$work/helpers/umu-run" <<'STUB'
#!/usr/bin/env bash
printf '%s\n' "$@" "$FERVOR_DATA_DIR" "$PROTONPATH" > "$TRACE"
printf '%s\n' "${PRESSURE_VESSEL_FILESYSTEMS_RW:-}" > "$TRACE.mounts"
STUB
chmod +x "$work/helpers/umu-run"

export TRACE="$work/invocation"
export PATH="$work/helpers:$PATH" PROTONPATH="$work/proton"
export FERVOR_LINUX_DATA="$work/run data" FERVOR_LINUX_CACHE="$work/cache"
export FERVOR_LINUX_LOG="$work/session logs/custom.txt" FERVOR_LINUX_CONFIG=/dev/null
export WINEPREFIX="/mnt/fervor-zip-test-prefix-$$" PRESSURE_VESSEL_FILESYSTEMS_RW="/media/fervor-zip-test-$$"
unset FERVOR_GAME_EXE FERVOR_DATA_DIR FERVOR_CACHE_DIR FERVOR_PIPELINE_CACHE_DIR
printf 'original playback log\n' > "$FERVOR_LINUX_LOG"
# Use the same conversion as the actual launch and check argument boundaries.
# shellcheck source=linux/common.sh
source "$linux_dir/common.sh"
bash "$package/linux/run.sh" --zip-logs
diff -u <(printf '%s\n' "$package/bin/fervor-engine.exe" zip-logs --play-log \
    "$(fervor_to_wine_path "$FERVOR_LINUX_LOG")" "$(fervor_to_wine_path "$FERVOR_LINUX_DATA/data")" "$PROTONPATH") "$TRACE"
test "$(cat "$FERVOR_LINUX_LOG")" = 'original playback log'
mounts=":$(cat "$TRACE.mounts"):"
[[ "$mounts" == *":$WINEPREFIX:"* && "$mounts" == *":$PRESSURE_VESSEL_FILESYSTEMS_RW:"* ]]
if [[ "$work" == /mnt/* ]]; then
  for path in "$package" "$FERVOR_LINUX_DATA" "$(dirname "$FERVOR_LINUX_LOG")"; do
    [[ "$mounts" == *":$path:"* ]]
  done
fi

# Even without a play log the configured title directory can contain crashes.
export FERVOR_LINUX_LOG="$work/no-play.log" FERVOR_DATA_DIR='D:\existing title data'
bash "$package/linux/run.sh" --zip-logs
diff -u <(printf '%s\n' "$package/bin/fervor-engine.exe" zip-logs "$FERVOR_DATA_DIR" "$PROTONPATH") "$TRACE"
test ! -e "$FERVOR_LINUX_LOG"
test "$(cat "$TRACE.mounts")" = "$(fervor_collect_pv_paths "$package" "$FERVOR_LINUX_DATA" "$FERVOR_LINUX_CACHE" "$WINEPREFIX")"

if [[ "$work" == /mnt/* ]]; then
  # The configured data may be inside the same cache mounted during gameplay.
  title_data="$FERVOR_LINUX_CACHE/custom title data"
  mkdir -p "$title_data"
  FERVOR_DATA_DIR="$(fervor_to_wine_path "$title_data")"
  bash "$package/linux/run.sh" --zip-logs
  mounts=":$(cat "$TRACE.mounts"):"
  [[ "$mounts" == *":$title_data:"* && "$mounts" == *":$FERVOR_LINUX_CACHE:"* ]]

  # The launcher's default data child may itself be a link to another mount.
  export FERVOR_LINUX_DATA="$prefix/launcher"
  mkdir -p "$FERVOR_LINUX_DATA"
  ln -s "$title_data" "$FERVOR_LINUX_DATA/data"
  unset FERVOR_DATA_DIR
  bash "$package/linux/run.sh" --zip-logs
  [[ ":$(cat "$TRACE.mounts"):" == *":$title_data:"* ]]

  # A prefix can map a different drive to the same host volume.
  export WINEPREFIX="$prefix" FERVOR_DATA_DIR='D:\..\custom title data'
  mkdir -p "$WINEPREFIX/pfx/dosdevices"
  ln -s "$FERVOR_LINUX_CACHE" "$WINEPREFIX/pfx/dosdevices/d:"
  bash "$package/linux/run.sh" --zip-logs
  mounts=":$(cat "$TRACE.mounts"):"
  [[ "$mounts" == *":$title_data:"* && "$mounts" == *":$FERVOR_LINUX_CACHE:"* ]]
  export FERVOR_DATA_DIR='E:\custom title data'
  bash "$package/linux/run.sh" --zip-logs
  test "$(cat "$TRACE.mounts")" = "$(fervor_collect_pv_paths "$package" "$FERVOR_LINUX_DATA" "$FERVOR_LINUX_CACHE" "$WINEPREFIX")"
fi

if [[ "$work" == /mnt/* ]]; then
  mkdir -p "$FERVOR_LINUX_CACHE/pipelines" "$FERVOR_LINUX_CACHE/custom pipelines"
  export FERVOR_DATA_DIR=' "D:\custom title data" ' FERVOR_CACHE_DIR='D:/'
  export FERVOR_PIPELINE_CACHE_DIR=' "D:\custom pipelines" '
  bash "$package/linux/run.sh" --zip-logs
  mounts=":$(cat "$TRACE.mounts"):"
  for path in "$title_data" "$FERVOR_LINUX_CACHE" "$FERVOR_LINUX_CACHE/custom pipelines"; do
    [[ "$mounts" == *":$path:"* ]]
  done
  # A settings-only pipeline_cache_dir elsewhere under this cache is reachable too.
  unset FERVOR_PIPELINE_CACHE_DIR
  bash "$package/linux/run.sh" --zip-logs
  [[ ":$(cat "$TRACE.mounts"):" == *":$FERVOR_LINUX_CACHE:"* ]]
fi
