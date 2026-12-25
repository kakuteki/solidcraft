set -e
MAIN=$1; B="cargo build -p solidcraft-cli --profile ci --config profile.ci.debug=false"
$B; cp target/ci/solidcraft-cli /tmp/cli-new
git fetch -q --depth=1 https://github.com/tangency-labs/solidcraft $MAIN && git checkout -q FETCH_HEAD -- solidcore crates && git diff --cached --stat | tail -6
$B; cp target/ci/solidcraft-cli /tmp/cli-old
cmp /tmp/cli-new /tmp/cli-old && { echo SAME BINARY; exit 1; }
for w in "0 1" "1000 1" "1000 2"; do set -- $w
 [ $1 = 0 ] || export SKIP_KNOWN=1
 echo "== before, $w"; python3 probe37012/probe.py /tmp/cli-old /tmp/old-$1-$2.json $1 4 $2 | cut -c1-260 | head -12
 echo "== after, $w"; python3 probe37012/probe.py /tmp/cli-new /tmp/new-$1-$2.json $1 4 $2 | cut -c1-260 | head -12
 python3 probe37012/compare.py /tmp/old-$1-$2.json /tmp/new-$1-$2.json | cut -c1-420
done
