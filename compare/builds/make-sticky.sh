#!/bin/sh
# position: sticky's check (blitz-dom change 17): the bench Tracker with its frosted header as
# a sticky child of the list (compare/harness/sticky-header.patch) and as the overlay it was
# (frosted-header.patch), both on hosts/calyx-quickjs-st (the branch's host: cargo build
# --profile dist --features screenshot). Columns st-sticky, st-sticky-off (the same bundle
# under another id, which run.mjs starts with SEPAL_BACKDROP=0) and st-overlay of
# compare/harness/run.mjs. Run from the repository root.
set -e
root=$PWD
out=$root/compare/builds
# bench <dist name> <patch>: the bench Tracker with a patch, moved to compare/builds/<dist name>.
bench() {
	git apply "$2"
	code=0
	VITE_BENCH=1 pnpm --filter tracker build >/dev/null || code=$?
	git apply -R "$2"
	[ $code -eq 0 ] || exit $code
	rm -rf "${out:?}/$1"
	mv examples/tracker/dist "$out/$1"
}
bench dist-st-sticky "$root/compare/harness/sticky-header.patch"
bench dist-st-overlay "$root/compare/harness/frosted-header.patch"
# The same sticky header without z-10. Before blitz-dom change 18 only this one was under the
# list's scrollbar: a z-indexed box was lifted out of the list into the enclosing stacking context.
sed 's/ sticky top-0 z-10 backdrop-blur/ sticky top-0 backdrop-blur/' "$root/compare/harness/sticky-header.patch" >/tmp/sticky-header-z0.patch
bench dist-st-sticky-z0 /tmp/sticky-header-z0.patch
# The tests read the normal build.
pnpm --filter tracker build >/dev/null
cd "$out"
for column in st-sticky:st-sticky st-sticky-off:st-sticky st-overlay:st-overlay st-sticky-z0:st-sticky-z0; do
	name=${column%%:*} dist=${column#*:}
	id=$(echo "$name" | tr -d -)
	rm -rf "${out:?}/dist-$name.tmp" "${out:?}/out-$name" "${out:?}/Tracker-$name.app"
	cp -R "dist-$dist" "dist-$name.tmp"
	node -e "const f='dist-$name.tmp/app.json',m=JSON.parse(require('fs').readFileSync(f));m.id='com.compare.tracker.$id';require('fs').writeFileSync(f,JSON.stringify(m,null,'\t'))"
	hosts/calyx-quickjs-st --bundle "dist-$name.tmp" "out-$name"
	mv "out-$name/Tracker.app" "Tracker-$name.app"
	rm -rf "${out:?}/out-$name" "${out:?}/dist-$name.tmp"
done
rm -rf "${out:?}/dist-st-sticky" "${out:?}/dist-st-overlay" "${out:?}/dist-st-sticky-z0"
