#!/bin/sh
# The live resize fix's builds (wgpu-hal change 4): the bench Tracker, plain and with
# compare/harness/frosted-header.patch, on hosts/calyx-quickjs-rf (this branch's host:
# cargo build --profile dist --features screenshot). Columns rf-fixed and rff-fixed of
# compare/harness/run.mjs; what they are measured against is bf-on and bff-on
# (make-backdrop.sh), the same Tracker on the host before the fix. Run from the repository root.
set -e
root=$PWD
out=$root/compare/builds
patch=$root/compare/harness/frosted-header.patch
# bench <dist name> [patch]: the bench Tracker, moved to compare/builds/<dist name>.
bench() {
	[ -z "$2" ] || git apply "$2"
	status=0
	VITE_BENCH=1 pnpm --filter tracker build >/dev/null || status=$?
	[ -z "$2" ] || git apply -R "$2"
	[ $status -eq 0 ] || exit $status
	rm -rf "$out/$1"
	mv examples/tracker/dist "$out/$1"
}
bench dist-rf
bench dist-rff "$patch"
# The tests read the normal build.
pnpm --filter tracker build >/dev/null
cd "$out"
for column in rf-fixed:rf rff-fixed:rff; do
	name=${column%%:*} dist=${column#*:}
	id=$(echo "$name" | tr -d -)
	rm -rf "dist-$name.tmp" "out-$name" "Tracker-$name.app"
	cp -R "dist-$dist" "dist-$name.tmp"
	node -e "const f='dist-$name.tmp/app.json',m=JSON.parse(require('fs').readFileSync(f));m.id='com.compare.tracker.$id';require('fs').writeFileSync(f,JSON.stringify(m,null,'\t'))"
	hosts/calyx-quickjs-rf --bundle "dist-$name.tmp" "out-$name"
	mv "out-$name/Tracker.app" "Tracker-$name.app"
	rm -rf "out-$name" "dist-$name.tmp"
done
rm -rf dist-rf dist-rff
