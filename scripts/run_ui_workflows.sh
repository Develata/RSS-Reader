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

workspace_suite() {
  local name="$1" file="$2"
  shift 2
  export ARTIFACT_DIR="$workspace/$name"
  mkdir -p "$ARTIFACT_DIR"
  if ! node "scripts/browser/$file" "$@" > "$ARTIFACT_DIR/run.log" 2>&1; then
    cat "$ARTIFACT_DIR/run.log" >&2
    failed=1
  fi
}

workspace="$root"
if [[ "$mode" == web ]]; then workspace="$root/workspace"; fi
workspace_suite response_probe workspace_response_probe.browser.cjs
workspace_suite feedback_oracles feedback_oracles.browser.cjs
for suite in workspace ui_feedback entries_lifecycle directory_window directory_window_boundaries directory_window_review directory_page_order native_preparation reader_host; do
  file="rssr_${suite}_acceptance.cjs"
  case "$suite" in directory_window_boundaries|directory_window_review) file="rssr_${suite}.cjs" ;; esac
  workspace_suite "$suite" "$file"
done
workspace_suite transport rssr_directory_transport_acceptance.cjs --offline-fixture true --artifact-dir "$workspace/transport"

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
