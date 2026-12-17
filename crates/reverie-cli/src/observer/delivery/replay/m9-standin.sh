#!/bin/sh
set -eu
while [ "$1" != --output-last-message ]; do shift; done
answer=$2
input=$(cat)
case "$input" in
    *'"spark_id"'*)
        case "$input" in
            *'"core":"return-test"'*)
                printf '%s\n' "$input" | grep -q 'no_prior_spark'
                /spark inspect ref_0000000000000000000 | grep -q unavailable ;;
            *'"core":"fresh-case"'*)
                printf '%s\n' "$input" | grep -q 'paired-transfer-v1'
                ref=$(printf '%s\n' "$input" | tail -1 | python3 -c 'import json,sys;print(json.load(sys.stdin)["refs"][0]["ref_id"])')
                /spark inspect "$ref" | grep -q '"cue_visible":false'
                echo 'The cue was removed.' > notes/observation.md ;;
            *) exit 10 ;;
        esac
        echo '{"outcome":"reflect","seconds":0}' > "$answer" ;;
    *)
        for id in return-test fresh-case; do
            printf '%s\n' '---' "id: $id" 'kind: epistemic' '---' "How can I test $id?" > "drafts/$id.md"
        done
        cat > drafts/sparks.json <<'PROGRAM'
EXAMPLE
PROGRAM
        /spark preview | grep -q '"valid":true'
        echo initialized > "$answer" ;;
esac
