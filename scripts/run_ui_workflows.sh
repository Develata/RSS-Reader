#!/usr/bin/env bash
# Run the same suites used by CI against an already-built page, server and fixture tool.
set -euo pipefail
cd "$(dirname "$0")/.."
mode="${1:-web}"
case "$mode" in web|workspace) ;; *) echo "usage: bash scripts/run_ui_workflows.sh [web|workspace] [new-output-directory]" >&2; exit 2 ;; esac
if [[ -n "${2:-}" ]]; then
  mkdir -p "$(dirname "$2")"
  mkdir "$2"  # Never mix a previous execution into a new receipt.
  root="$(cd "$2" && pwd)"
else
  mkdir -p target/ui-workflows
  root="$(mktemp -d "$PWD/target/ui-workflows/run.XXXXXX")"
fi
echo "UI evidence: $root"
failed=0

workspace="$root"
if [[ "$mode" == web ]]; then workspace="$root/workspace"; fi

workspace_suite() {
  local name="$1" file="rssr_${1}_acceptance.cjs"
  local options=()
  case "$name" in
    response_probe) file=workspace_response_probe.browser.cjs ;;
    feedback_oracles) file=feedback_oracles.browser.cjs ;;
    directory_window_boundaries|directory_window_review) file="rssr_${name}.cjs" ;;
    transport) file=rssr_directory_transport_acceptance.cjs
      options=(--offline-fixture true --artifact-dir "$workspace/transport") ;;
  esac
  local output="$workspace/$name"
  mkdir -p "$output"
  ARTIFACT_DIR="$output" node "scripts/browser/$file" ${options[@]+"${options[@]}"} > "$output/run.log" 2>&1 || {
    cat "$output/run.log" >&2
    return 1
  }
}

# Each lane owns a server port. Suites already have separate profiles, SQLite
# libraries and evidence directories. Keep both failure reports if either fails.
workspace_lane() (
  export RSSR_WORKSPACE_PORT="$1"
  shift
  local status=0 suite
  for suite in "$@"; do workspace_suite "$suite" || status=1; done
  return "$status"
)

base_port="${RSSR_WORKSPACE_PORT:-8119}"
workspace_lane "$((base_port + 1))" reader_host ui_feedback css_shell native_preparation directory_window_boundaries directory_page_order &
reader_lane=$!
workspace_lane "$base_port" response_probe feedback_oracles workspace entries_lifecycle directory_window directory_window_review transport || failed=1
wait "$reader_lane" || failed=1

if [[ "$mode" == web ]]; then
  args=(--skip-build --server-bin "${RSSR_WEB_BIN:-target/debug/rssr-web}"
    --fixture-bin "${RSSR_FIXTURE_BIN:-target/debug/examples/browser_fixture_library}"
    --static-dir "${PUBLIC_DIR:-target/dx/rssr-app/release/web/public}"
    --port "${RSSR_MATRIX_WEB_PORT:-8091}")
  if [[ -n "${CHROME_BIN:-}" ]]; then args+=(--chrome-bin "$CHROME_BIN"); fi
  for group in default amethyst-glass theme-matrix feed-smoke acceptance; do
    case "$group" in
      default) options=(--suite regression) ;;
      amethyst-glass) options=(--suite regression --preset amethyst-glass) ;;
      acceptance) options=(--suite acceptance --long) ;;
      *) options=(--suite "$group") ;;
    esac
    bash scripts/run_server_web_regression.sh "${args[@]}" "${options[@]}" --log-dir "$root/web/$group" || failed=1
  done
  python3 scripts/check_ui_feedback_matrix.py --profile web --evidence "$root" --output "$root/workflow-results.json" || failed=1
fi
exit "$failed"
