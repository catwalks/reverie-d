# This network namespace has no host network interfaces. Its PID 1 owns
# both the provider adapter and the independent elapsed time watchdog.
set -eu
umask 077
ip link set lo up
exec /usr/bin/python3 -ISB provider.py "$@"
