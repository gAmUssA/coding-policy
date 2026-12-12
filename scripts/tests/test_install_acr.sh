#!/usr/bin/env bash
# Outcome-based tests for install-acr.sh with a stubbed `gh`.
#
# The stub "downloads" a tarball holding a fake `acr`, plus a checksums.txt the
# case controls.
#
# Covers:
#   1. matching digest, matching version   -> installed, binary runs
#   2. digest differs                      -> exit 1, nothing installed
#   3. checksums.txt lacks the asset       -> exit 1, nothing installed
#   4. binary reports another version      -> exit 1
#   5. download fails                      -> exit 1, nothing installed
#   6. bad version argument, missing args  -> exit 2
#
# Run: bash scripts/tests/test_install_acr.sh
set -uo pipefail

# The runner's per-suite token binds this suite's summary line to this
# suite (scripts/run-tests.sh header). Unset it so a harness run from
# here prints an empty token and never stands in for this one.
SUMMARY_TOKEN="${TEST_SUMMARY_TOKEN:-}"
unset TEST_SUMMARY_TOKEN

SCRIPT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)/install-acr.sh"
[[ -f "$SCRIPT" && -r "$SCRIPT" ]] || { echo "fatal: script not readable at $SCRIPT" >&2; exit 2; }
command -v jq >/dev/null 2>&1 || { echo "fatal: jq required" >&2; exit 2; }

PASS=0; FAIL=0
pass() { PASS=$((PASS+1)); }
fail() { FAIL=$((FAIL+1)); echo "  FAIL: $1" >&2; }
cleanup() { [[ -n "${TMP:-}" ]] && ! rm -rf "$TMP" && echo "warn: could not remove $TMP" >&2; return 0; }
fatal() { echo "fatal: $1 — check that \$TMPDIR is writable, then rerun" >&2; exit 2; }

# platform asset name the script will ask for
asset_name() {
  local os arch
  case "$(uname -s)" in Linux) os=linux ;; Darwin) os=darwin ;; *) echo "unsupported"; return ;; esac
  case "$(uname -m)" in x86_64|amd64) arch=amd64 ;; *) arch=arm64 ;; esac
  printf 'acr-%s-%s.tar.gz' "$os" "$arch"
}

# fixture <case-dir> <reported-version> <digest-mode: good|bad|missing> <gh-exit>
fixture() {
  local d="$1" reported="$2" mode="$3" ghx="$4" asset digest
  asset="$(asset_name)"
  mkdir -p "$d/src" "$d/bin" "$d/dl" || fatal "cannot create $d"
  printf '#!/usr/bin/env bash\necho "%s (deadbeef)"\n' "$reported" > "$d/src/acr" || fatal "cannot write the fake acr"
  chmod +x "$d/src/acr" || fatal "cannot chmod the fake acr"
  tar -czf "$d/dl/$asset" -C "$d/src" acr || fatal "cannot tar the fake acr"
  if command -v sha256sum >/dev/null 2>&1; then digest=$(sha256sum "$d/dl/$asset" | awk '{print $1}'); else digest=$(shasum -a 256 "$d/dl/$asset" | awk '{print $1}'); fi
  case "$mode" in
    good) printf '%s  %s\n' "$digest" "$asset" > "$d/dl/checksums.txt" ;;
    bad) printf '%s  %s\n' "0000000000000000000000000000000000000000000000000000000000000000" "$asset" > "$d/dl/checksums.txt" ;;
    missing) printf '%s  %s\n' "$digest" "other.tar.gz" > "$d/dl/checksums.txt" ;;
  esac || fatal "cannot write checksums.txt"
  # the stub copies every file it was asked to fetch into --dir
  cat > "$d/bin/gh" <<STUB || fatal "cannot write the gh stub"
#!/usr/bin/env bash
[[ $ghx -ne 0 ]] && { echo "gh: simulated failure" >&2; exit $ghx; }
dir=""; while [[ \$# -gt 0 ]]; do [[ "\$1" == "--dir" ]] && dir="\$2"; shift; done
cp "$d/dl/"* "\$dir"/
STUB
  chmod +x "$d/bin/gh" || fatal "cannot chmod the gh stub"
}

# run <case-dir> <args...> -> OUT, ERR, RC
run() {
  local d="$1"; shift
  OUT="$(PATH="$d/bin:$PATH" bash "$SCRIPT" "$@" 2>"$TMP/err")"; RC=$?
  ERR="$(cat "$TMP/err")"
}

main() {
  TMP="$(mktemp -d)" || fatal "cannot create a temp dir"
  trap cleanup EXIT
  if [[ "$(asset_name)" == unsupported ]]; then echo "skip: unsupported platform"; echo "PASSED: all 0 checks"; echo "test-summary: passed=0 failed=0 token=${SUMMARY_TOKEN}"; exit 0; fi

  fixture "$TMP/1" 0.14.0 good 0; run "$TMP/1" v0.14.0 "$TMP/1/out"
  if [[ $RC -eq 0 && -x "$TMP/1/out/acr" ]] && jq -e '.installed == true and .version == "v0.14.0"' <<<"$OUT" >/dev/null 2>&1; then pass; else fail "good install: RC=$RC OUT=$OUT ERR=$ERR"; fi

  fixture "$TMP/2" 0.14.0 bad 0; run "$TMP/2" v0.14.0 "$TMP/2/out"
  if [[ $RC -eq 1 && ! -e "$TMP/2/out/acr" ]] && grep -q 'differs from checksums.txt' <<<"$ERR"; then pass; else fail "bad digest: RC=$RC ERR=$ERR"; fi

  fixture "$TMP/3" 0.14.0 missing 0; run "$TMP/3" v0.14.0 "$TMP/3/out"
  if [[ $RC -eq 1 && ! -e "$TMP/3/out/acr" ]] && grep -q 'lists no digest' <<<"$ERR"; then pass; else fail "missing digest: RC=$RC ERR=$ERR"; fi

  fixture "$TMP/4" 0.13.0 good 0; run "$TMP/4" v0.14.0 "$TMP/4/out"
  if [[ $RC -eq 1 ]] && grep -q "reports '0.13.0'" <<<"$ERR"; then pass; else fail "wrong version: RC=$RC ERR=$ERR"; fi

  fixture "$TMP/5" 0.14.0 good 3; run "$TMP/5" v0.14.0 "$TMP/5/out"
  if [[ $RC -eq 1 && ! -e "$TMP/5/out/acr" ]] && grep -q 'cannot download' <<<"$ERR"; then pass; else fail "download fails: RC=$RC ERR=$ERR"; fi

  run "$TMP/1" 0.14.0 "$TMP/1/out2"
  if [[ $RC -eq 2 && -z "$OUT" ]] && grep -q 'not a vMAJOR' <<<"$ERR"; then pass; else fail "bad version arg: RC=$RC ERR=$ERR"; fi
  run "$TMP/1" v0.14.0
  if [[ $RC -eq 2 ]] && grep -q usage <<<"$ERR"; then pass; else fail "missing arg: RC=$RC ERR=$ERR"; fi

  echo "─────────────────────────────────────────────"
  if (( FAIL > 0 )); then echo "FAILED: ${FAIL} of $((PASS+FAIL)) checks" >&2; exit 1; fi
  echo "PASSED: all ${PASS} checks"
  echo "test-summary: passed=${PASS} failed=${FAIL} token=${SUMMARY_TOKEN}"
}

if [[ "${BASH_SOURCE[0]}" == "${0}" ]]; then
  main "$@"
fi
