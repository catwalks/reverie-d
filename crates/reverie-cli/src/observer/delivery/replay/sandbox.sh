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
mkdir -p usr/bin usr/lib dev proc tmp work reply etc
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
if [ -d /usr/lib64 ]; then
    mkdir usr/lib64
    readonly_bind /usr/lib64 usr/lib64
    ln -s usr/lib64 lib64
fi
for f in null zero urandom random; do
    touch "dev/$f"
    mount --bind "/dev/$f" "dev/$f"
done
mount -t proc -o nosuid,nodev,noexec,ro proc proc
printf 'notebook:x:0:0:Notebook:/tmp/home:/bin/sh\n' > etc/passwd
printf 'notebook:x:0:\n' > etc/group
mkdir -p tmp/home/.codex
touch choice.json codex
readonly_bind "$base/choice.json" choice.json
readonly_bind "$base/adapter" codex
readonly_bind "$work" work
for dir in notes drafts; do
    mount --bind "$work/$dir" "work/$dir"
    mount -o remount,bind,nosuid,nodev,noexec "work/$dir"
done
mount --bind "$base/reply" reply
mount -o remount,bind,nosuid,nodev,noexec reply
mount -o remount,ro,nosuid,nodev tmpfs .
mount -t tmpfs -o size=64M,nosuid,nodev tmpfs tmp
mkdir -p tmp/home/.codex
export HOME=/tmp/home CODEX_HOME=/tmp/home/.codex USER=notebook SHELL=/bin/sh
export PATH=/usr/bin:/bin LANG=C.UTF-8
# No host command or environment survives this point. The exec'd adapter
# becomes PID 1. The kernel tears down its descendants on exit.
exec /usr/sbin/chroot . /usr/bin/setpriv --no-new-privs --bounding-set=-all \
    /bin/sh -ec 'cd /work; exec /codex "$@"' run "$@"
