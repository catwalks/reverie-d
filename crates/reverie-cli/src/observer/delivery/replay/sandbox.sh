# Run via unshare in new Linux mount, network, IPC, PID and user namespaces.
# The root is thrown away with the namespace. There is no fallback to the host.
set -eu
umask 077
base=$1
work=$2
shift 2
root="$base/root"
mount --make-rprivate /
mount -t tmpfs -o size=128M,nosuid,nodev tmpfs "$root"
cd "$root"
mkdir -p usr/bin usr/lib dev proc tmp work reply etc notebook
ln -s usr/bin bin
ln -s usr/lib lib
readonly_bind() {
    mount --bind "$1" "$2"
    mount -o remount,bind,ro,nosuid "$2"
}
readonly_bind /usr/bin usr/bin
arch=$(uname -m)-linux-gnu
mkdir "usr/lib/$arch"
readonly_bind "/usr/lib/$arch" "usr/lib/$arch"
stdlib=$(/usr/bin/python3 -ISB -c 'import sys; print("python%d.%d" % sys.version_info[:2])')
mkdir "usr/lib/$stdlib"
readonly_bind "/usr/lib/$stdlib" "usr/lib/$stdlib"
if [ -d /usr/lib64 ]; then
    mkdir usr/lib64
    readonly_bind /usr/lib64 usr/lib64
    ln -s usr/lib64 lib64
fi
for f in null zero urandom random full; do
    touch "dev/$f"
    mount --bind "/dev/$f" "dev/$f"
done
if [ -f "$base/bwrap" ]; then
    # A nested Bubblewrap needs its own uid/gid maps and a real mount
    # root. Only this inner PID namespace is visible in procfs.
    mount -t proc -o nosuid,nodev,noexec proc proc
    mount --bind proc/sys proc/sys
    mount -o remount,bind,ro proc/sys
    touch dev/tty
    mount --bind /dev/null dev/tty
    mkdir codex-resources local
    touch codex-resources/bwrap local/rg codex-code-mode-host
    readonly_bind "$base/bwrap" codex-resources/bwrap
    readonly_bind "$base/rg" local/rg
    readonly_bind "$base/codex-code-mode-host" codex-code-mode-host
    user=1000
else
    mount -t proc -o nosuid,nodev,noexec,ro proc proc
    user=0
fi
printf 'notebook:x:%s:%s:Notebook:/notebook:/bin/sh\n' "$user" "$user" > etc/passwd
printf 'notebook:x:%s:\n' "$user" > etc/group
if [ -f "$base/spark" ]; then
    touch spark
    mkdir spark-results
    readonly_bind "$base/spark" spark
    readonly_bind "$base/results" spark-results
fi
touch choice.json codex
readonly_bind "$base/choice.json" choice.json
readonly_bind "$base/adapter" codex
mkdir -p work/released work/notes work/drafts
touch work/GUIDE.md
readonly_bind "$work/GUIDE.md" work/GUIDE.md
readonly_bind "$work/released" work/released
for dir in notes drafts; do
    mount --bind "$work/$dir" "work/$dir"
    mount -o remount,bind,nosuid,nodev,noexec "work/$dir"
done
mount --bind "$base/reply" reply
mount -o remount,bind,nosuid,nodev,noexec reply
mount -o remount,ro,nosuid,nodev tmpfs .
mount -t tmpfs -o size=64M,nosuid,nodev tmpfs tmp
mount -t tmpfs -o size=64M,nosuid,nodev tmpfs notebook
mkdir -p notebook/.codex
unset OLDPWD
export PWD=/work
export HOME=/notebook CODEX_HOME=/notebook/.codex USER=notebook SHELL=/bin/sh
export PATH=/local:/usr/bin:/bin LANG=C.UTF-8
# A trusted namespace init reports a successful exec. The marker descriptor
# is never inherited by the adapter. Exiting PID 1 reaps the whole namespace.
exec 3>"$base/started"
set -- /usr/bin/python3 -ISB -c '
import os
import subprocess
import sys

peer = subprocess.Popen(["/codex", *sys.argv[1:]], cwd="/work", close_fds=True)
os.write(3, b"1")
os.close(3)
sys.exit(0 if peer.wait() == 0 else 1)
' "$@"
if [ "$user" = 1000 ]; then
    /usr/sbin/pivot_root . .
    umount -l .
    cd /
    exec /usr/bin/unshare --user --map-user 1000 --map-group 1000 \
        /usr/bin/setpriv --no-new-privs "$@"
fi
exec /usr/sbin/chroot . /usr/bin/setpriv --no-new-privs --bounding-set=-all "$@"
