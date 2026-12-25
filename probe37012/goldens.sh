set -e
MAIN=$1; cd solidcore; set -a; . scripts/upstream-pin.env; set +a
git init -q upstream && git -C upstream fetch -q --depth 1 "$UPSTREAM_REPO" "$UPSTREAM_COMMIT" && git -C upstream checkout -q --detach "$UPSTREAM_COMMIT"
B="cargo build --profile goldens --config profile.goldens.incremental=false -p goldens"
$B; g=$(find bin target -path '*goldens/goldens' -type f 2>/dev/null | head -1); echo "binary $g"; cp $g /tmp/g-new
git fetch -q --depth=1 https://github.com/tangency-labs/solidcraft $MAIN; (cd .. && git checkout -q FETCH_HEAD -- solidcore)
$B; cp $g /tmp/g-old; cmp /tmp/g-new /tmp/g-old && { echo SAME BINARY; exit 1; }
U="--unit blend.* --unit offset.* --unit sweep.* --unit topology.brep* --unit surface.offset_surface"
set -f; mkdir -p /tmp/base; r=0
/tmp/g-old $U --bless --soundness --goldens-dir /tmp/base --jobs 4 --no-report 2>&1 | tail -8; cp -r /tmp/base /tmp/head
/tmp/g-new $U --bless --soundness --goldens-dir /tmp/head --jobs 4 --no-report 2>&1 | tail -8
wc -l /tmp/base/*.jsonl | tail -1; echo "== results_diff"; python3 -I scripts/ci/results_diff.py /tmp/base /tmp/head --body /dev/null; diff -rq /tmp/base /tmp/head && echo "== byte for byte the same"
