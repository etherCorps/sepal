#!/bin/sh
# Backdrop-filter step 4's builds (PR #38): eight bundles of the bench Tracker, the bf-* and
# bff-* columns of compare/harness/run.mjs. Run from the repository root, on the branch, with:
#   hosts/calyx-quickjs-bf       the branch's host: cargo build --profile dist --features screenshot
#   hosts/calyx-quickjs-bf-main  main's, built the same way in a worktree of main
#   hosts/calyx-alpha1           bin/calyx of @ethercorps/calyx-darwin-arm64@0.3.0-alpha.1
#   ALPHA1=<dir>                 a worktree of v0.3.0-alpha.1, after `pnpm install`
# The branch and main share one Tracker: neither changed it, or the runtime, since main.
# 0.3.0-alpha.1 gets its own, from its tag. bff-*: with compare/harness/frosted-header.patch.
# bf-off and bff-off are bf-on and bff-on run with SEPAL_BACKDROP=0 (run.mjs, COLUMNS).
set -e
: "${ALPHA1:?set ALPHA1 to a worktree of v0.3.0-alpha.1}"
root=$PWD
out=$root/compare/builds
patch=$root/compare/harness/frosted-header.patch
# bench <repo> <dist name> [patch]: the bench Tracker of <repo>, moved to compare/builds/<dist name>.
bench() {
	cd "$1"
	[ -z "$3" ] || git apply "$3"
	status=0
	VITE_BENCH=1 pnpm --filter tracker build >/dev/null || status=$?
	[ -z "$3" ] || git apply -R "$3"
	[ $status -eq 0 ] || exit $status
	rm -rf "$out/$2"
	mv examples/tracker/dist "$out/$2"
	cd "$root"
}
bench "$root" dist-bf
bench "$root" dist-bff "$patch"
bench "$ALPHA1" dist-bf-alpha1
bench "$ALPHA1" dist-bff-alpha1 "$patch"
# The tests read the normal build.
pnpm --filter tracker build >/dev/null
cd "$out"
for column in bf-on:quickjs-bf:bf bf-off:quickjs-bf:bf bf-main:quickjs-bf-main:bf bf-alpha1:alpha1:bf-alpha1 \
	bff-on:quickjs-bf:bff bff-off:quickjs-bf:bff bff-main:quickjs-bf-main:bff bff-alpha1:alpha1:bff-alpha1; do
	name=${column%%:*} rest=${column#*:}
	host=${rest%%:*} dist=${rest#*:}
	id=$(echo "$name" | tr -d -)
	rm -rf "dist-$name.tmp" "out-$name" "Tracker-$name.app"
	cp -R "dist-$dist" "dist-$name.tmp"
	node -e "const f='dist-$name.tmp/app.json',m=JSON.parse(require('fs').readFileSync(f));m.id='com.compare.tracker.$id';require('fs').writeFileSync(f,JSON.stringify(m,null,'\t'))"
	"hosts/calyx-$host" --bundle "dist-$name.tmp" "out-$name"
	mv "out-$name/Tracker.app" "Tracker-$name.app"
	rm -rf "out-$name" "dist-$name.tmp"
done
rm -rf dist-bf dist-bff dist-bf-alpha1 dist-bff-alpha1
