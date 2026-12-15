//! One bounded NDJSON exchange per local connection. I/O workers have no
//! database access. A single receiver owns all delivery transitions.
use std::io::{self, BufRead, BufReader, Read, Write};
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
    mpsc,
};
#[cfg(unix)]
use std::time::Duration;

use interprocess::local_socket::{ListenerOptions, Name, Stream, prelude::*};
use serde::{Serialize, de::DeserializeOwned};

use super::protocol::{Reply, Request};
use crate::files::Location;

pub(super) struct Exchange {
    pub request: Request,
    pub response: mpsc::Sender<Reply>,
}

fn name(home: &Location) -> io::Result<Name<'static>> {
    #[cfg(unix)]
    {
        home.socket_path()
            .to_fs_name::<interprocess::local_socket::GenericFilePath>()
            .map(Name::into_owned)
    }
    #[cfg(windows)]
    {
        let suffix = reverie_core::projection::revision(
            &home.socket_path().to_string_lossy().to_lowercase(),
        );
        format!("reverie-{suffix}")
            .to_ns_name::<interprocess::local_socket::GenericNamespaced>()
            .map(Name::into_owned)
    }
}

fn read<T: DeserializeOwned>(stream: impl Read, max: u64) -> io::Result<T> {
    let mut line = vec![];
    BufReader::new(stream.take(max + 1)).read_until(b'\n', &mut line)?;
    if line.len() as u64 > max || !line.ends_with(b"\n") {
        return Err(io::Error::other("invalid_frame"));
    }
    serde_json::from_slice(&line).map_err(|_| io::Error::other("invalid_frame"))
}

fn write(stream: &mut Stream, value: &impl Serialize) -> io::Result<()> {
    let mut bytes = serde_json::to_vec(value)?;
    bytes.push(b'\n');
    stream.write_all(&bytes)?;
    stream.flush()
}

fn connection(mut stream: Stream, tx: mpsc::SyncSender<Exchange>) -> io::Result<()> {
    #[cfg(unix)]
    {
        stream.set_recv_timeout(Some(Duration::from_secs(5)))?;
        stream.set_send_timeout(Some(Duration::from_secs(5)))?;
    }
    let request = read(&stream, 4096)?;
    let (response, reply) = mpsc::channel();
    tx.send(Exchange { request, response })
        .map_err(|_| io::Error::other("stopped"))?;
    let message = reply.recv().map_err(|_| io::Error::other("stopped"))?;
    if write(&mut stream, &message).is_err()
        && let Reply::Granted { context, .. } = message
    {
        let _ = tx.send(Exchange {
            request: Request::Disconnect { context },
            response: mpsc::channel().0,
        });
    }
    Ok(())
}

pub(super) fn listen(home: &Location) -> io::Result<mpsc::Receiver<Exchange>> {
    let options = ListenerOptions::new().name(name(home)?);
    #[cfg(unix)]
    home.prepare_socket()?;
    #[cfg(target_os = "linux")]
    let options = {
        use interprocess::os::unix::local_socket::ListenerOptionsExt;
        options.mode(0o600)
    };
    #[cfg(windows)]
    let options = {
        use interprocess::os::windows::{
            local_socket::ListenerOptionsExt, security_descriptor::SecurityDescriptor,
        };
        let acl =
            SecurityDescriptor::deserialize(widestring::u16cstr!("D:P(D;;GA;;;NU)(A;;GA;;;OW)"))?;
        options.security_descriptor(acl)
    };
    let listener = options.create_sync()?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(home.socket_path(), std::fs::Permissions::from_mode(0o600))?;
    }
    let (tx, rx) = mpsc::sync_channel(16);
    let clients = Arc::new(AtomicUsize::new(0));
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(stream) = stream else { break };
            if clients.load(Ordering::Relaxed) >= 16 {
                continue;
            }
            let clients = clients.clone();
            let tx = tx.clone();
            clients.fetch_add(1, Ordering::Relaxed);
            std::thread::spawn(move || {
                let _ = connection(stream, tx);
                clients.fetch_sub(1, Ordering::Relaxed);
            });
        }
    });
    Ok(rx)
}

pub(super) fn call(home: &Location, request: &Request) -> io::Result<Reply> {
    let mut stream = Stream::connect(name(home)?)?;
    #[cfg(unix)]
    stream.set_recv_timeout(Some(Duration::from_secs(15)))?;
    write(&mut stream, request)?;
    read(stream, 16 << 20)
}
