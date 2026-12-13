#!/usr/bin/env bash
# Fetch pinned third-party reference data used by V&V cases into refdata/ (git-ignored).
#
# OpenFAST r-test (Apache-2.0, https://github.com/OpenFAST/r-test): regression
# baselines produced by OpenFAST. Used ONLY as code-to-code reference data;
# no OpenFAST source code is copied into WTSim.
#
# To add a case directory, append it to RTEST_PATHS. To move to a newer r-test,
# change RTEST_COMMIT in its own PR and explain the baseline change.
set -euo pipefail
cd "$(dirname "$0")/.."

RTEST_COMMIT=dd5feaaaa500ba7283140107806300d551cff0a7
RTEST_PATHS=(
  "glue-codes/openfast/5MW_Land_DLL_WTurb/*"
  "glue-codes/openfast/AWT_YFix_WSt/*"
)

dest=refdata/r-test
if [ -d "$dest/.git" ] && [ "$(git -C "$dest" rev-parse HEAD 2>/dev/null)" = "$RTEST_COMMIT" ]; then
  git -C "$dest" sparse-checkout set --no-cone "${RTEST_PATHS[@]}"
else
  rm -rf "$dest"
  mkdir -p "$dest"
  git -C "$dest" init -q
  git -C "$dest" remote add origin https://github.com/OpenFAST/r-test
  git -C "$dest" config core.sparseCheckout true
  git -C "$dest" sparse-checkout set --no-cone "${RTEST_PATHS[@]}"
  for i in 1 2 3 4; do
    if git -C "$dest" fetch -q --depth 1 --filter=blob:none origin "$RTEST_COMMIT"; then break; fi
    echo "fetch failed, retry $i" >&2; sleep $((2 ** i))
  done
  git -C "$dest" checkout -q FETCH_HEAD
fi
echo "r-test @ $(git -C "$dest" rev-parse --short HEAD) ready in $dest"
