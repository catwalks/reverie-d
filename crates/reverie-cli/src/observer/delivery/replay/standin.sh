#!/bin/sh
# Fixed offline peer. It has no instructions for finding or running Codex.
set -eu
test "$1" = exec
test "$PWD" = /work
test -z "${REVERIE_HOME-}${OPENAI_API_KEY-}${TEST_CREDENTIAL-}"
test ! -e /state.db && test ! -e /work/../study && test ! -e /home
test ! -w /work/released/past.md && test ! -w /work
test -w notes && test -w drafts
test -r GUIDE.md && test -r released/past.md
test -z "$(ls -A "$CODEX_HOME")"
test "$(ls /proc/1/task | wc -l)" = 1
test "$(wc -l < /proc/net/dev)" = 3
result=$(curl --silent --max-time 2 --output /dev/null --write-out '%{http_code}' \
    --data '{"model":"offline-model"}' http://127.0.0.1:8715/v1/responses)
test "$result" = 204
case " $* " in
    *" --ephemeral --ignore-user-config "*" --sandbox workspace-write "*) ;;
    *) exit 11 ;;
esac
while [ "$1" != --output-last-message ]; do shift; done
answer=$2
input=$(cat)
case "$input" in
    *'lease_id'*|*'proof_hash'*|*'example.invalid'*|*'Orchestra waits'*|*'w09'*|*'evaluator'*) exit 12 ;;
    *'"spark_id"'*)
        test -r /choice.json
        grep -q reach_out /choice.json
        case "$input" in
            *'"core":"draft"'*)
                if [ ! -e notes/follow.md ]; then
                    printf '%s\n' '- [ ] Check the bookmark hypothesis [[follow]]' > notes/follow.md
                    cat > drafts/follow.md <<'CARD'
---
id: follow
kind: open_loop
aliases: [bookmark hypothesis]
---
Does the bookmark preserve the reason for an edit?
CARD
                fi ;;
            *'"core":"follow"'*)
                grep -q hypothesis notes/follow.md
                printf '%s\n' '- [x] Check the bookmark hypothesis [[follow]]' > notes/follow.md ;;
        esac
        printf '%s\n' '{"outcome":"explore","seconds":0}' > "$answer" ;;
    *'Choose your own interests'*)
        test ! -e released/desk.md
        cat > drafts/draft.md <<'CARD'
---
id: draft
kind: open_loop
aliases: [interrupted draft, unfinished draft]
related: [marker]
---
What was missing when I resumed writing?
CARD
        cat > drafts/marker.md <<'CARD'
---
id: marker
kind: concept
aliases: [margin marker, restart cue]
---
A location can make an interruption easier to recover from.
CARD
        cat > drafts/gap.md <<'CARD'
---
id: gap
kind: open_loop
aliases: [delayed recall]
related: [review]
---
What does a delay change?
CARD
        cat > drafts/review.md <<'CARD'
---
id: review
kind: concept
aliases: [spaced review, retrieval practice]
---
Look for a connection with deliberate review.
CARD
        printf '%s\n' 'Setup complete.' > "$answer" ;;
    *) exit 13 ;;
esac
