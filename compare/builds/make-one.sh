#!/bin/sh
# One frame per size, one present per run-loop turn during a live resize: the bench Tracker
# on hosts/calyx-quickjs-one (the branch's host: cargo build --profile dist --features
# screenshot). Column rf-one of compare/harness/run.mjs; measured against rf-fixed
# (make-flicker.sh), the same Tracker on the host before it. Run from the repository root.
set -e
root=$PWD
out=$root/compare/builds
VITE_BENCH=1 pnpm --filter tracker build >/dev/null
rm -rf "${out:?}/dist-rf-one.tmp" "${out:?}/out-rf-one" "${out:?}/Tracker-rf-one.app"
mv examples/tracker/dist "$out/dist-rf-one.tmp"
# The tests read the normal build.
pnpm --filter tracker build >/dev/null
cd "$out"
node -e "const f='dist-rf-one.tmp/app.json',m=JSON.parse(require('fs').readFileSync(f));m.id='com.compare.tracker.rfone';require('fs').writeFileSync(f,JSON.stringify(m,null,'\t'))"
hosts/calyx-quickjs-one --bundle dist-rf-one.tmp out-rf-one
mv out-rf-one/Tracker.app Tracker-rf-one.app
rm -rf "${out:?}/out-rf-one" "${out:?}/dist-rf-one.tmp"
