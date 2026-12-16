# This network namespace has no host network interfaces. The only listener
# speaks the Responses protocol to the pinned local provider, or a 204 stub.
set -eu
umask 077
ip link set lo up
/usr/bin/python3 -ISB provider.py </dev/null &
bridge=$!
while [ ! -e ready ]; do
    kill -0 "$bridge"
    sleep 0.01
done
# Keep the bridge and its files outside the writer's view of /proc. The
# outer namespace also reaps the bridge if supervision is interrupted.
exec /usr/bin/unshare --pid --fork --kill-child=KILL /bin/sh -e sandbox.sh "$@"
