//! The kernel's messages about devices that come, go and get their drivers.
//!
//! They only say when to look: what is there is read from sysfs. So a lost message does no harm as long as the kernel
//! says that it lost one, which it does.

use crate::{Error, Wakeup, Wakeups};
use rustix::event::{PollFd, PollFlags, Timespec, poll};
use rustix::io::Errno;
use rustix::net::netlink::{KOBJECT_UEVENT, SocketAddrNetlink};
use rustix::net::{AddressFamily, RecvFlags, SocketFlags, SocketType, bind, recv, socket_with};
use std::io;
use std::os::fd::{AsFd as _, OwnedFd};
use std::time::{Duration, Instant};

/// The multicast group of the kernel's own messages.
const KERNEL: u32 = 1;

/// The kernel's limit for one message is 2 KiB of variables after the path.
const MESSAGE_MAX: usize = 8 * 1024;

/// A plug makes dozens of messages. The tree is read once they pause for this long.
const PAUSE: Duration = Duration::from_millis(100);

/// It is read after this long even when they never pause, as with a device that keeps enumerating.
const PAUSE_WAIT_MAX: Duration = Duration::from_secs(1);

/// The kernel's messages about USB devices and what hangs off them. Needs no root.
#[derive(Debug)]
pub struct Uevents {
    socket: OwnedFd,
    reader: Option<OwnedFd>,
}

impl Uevents {
    /// Starts to listen.
    ///
    /// # Errors
    ///
    /// When the kernel gives no socket for it, as in some containers.
    pub fn open() -> Result<Self, Error> {
        let flags = SocketFlags::CLOEXEC | SocketFlags::NONBLOCK;
        let socket = socket_with(AddressFamily::NETLINK, SocketType::DGRAM, flags, Some(KOBJECT_UEVENT));
        let socket = socket.map_err(failed)?;
        bind(&socket, &SocketAddrNetlink::new(0, KERNEL)).map_err(failed)?;
        Ok(Self { socket, reader: None })
    }

    /// Stops the wait when the other end of this pipe, socket or terminal closes.
    ///
    /// Without it a program that only prints would find out at the next change, maybe days later.
    #[must_use]
    pub fn until_closed(mut self, output: OwnedFd) -> Self {
        self.reader = Some(output);
        self
    }

    /// Takes every message that is there; whether one is about USB.
    fn drain(&self) -> Result<bool, Error> {
        let mut buffer = [0; MESSAGE_MAX];
        let mut about_usb = false;
        loop {
            match recv(&self.socket, &mut buffer[..], RecvFlags::empty()) {
                Ok((length, _)) => about_usb |= is_about_usb(&buffer[..length]),
                // the kernel dropped messages: any of them may have been about USB
                Err(Errno::NOBUFS) => about_usb = true,
                Err(Errno::INTR) => {}
                Err(Errno::AGAIN) => return Ok(about_usb),
                Err(error) => return Err(failed(error)),
            }
        }
    }

    /// Waits for a message, at most `limit`.
    fn poll(&self, limit: Option<Duration>) -> Result<Event, Error> {
        let limit = limit.map(|l| Timespec { tv_sec: l.as_secs().cast_signed(), tv_nsec: l.subsec_nanos().into() });
        let mut fds = vec![PollFd::new(&self.socket, PollFlags::IN)];
        // no flag asked for: a closed end is always reported
        fds.extend(self.reader.as_ref().map(|fd| PollFd::from_borrowed_fd(fd.as_fd(), PollFlags::empty())));
        loop {
            match poll(&mut fds, limit.as_ref()) {
                Err(Errno::INTR) => {}
                Err(error) => return Err(failed(error)),
                Ok(0) => return Ok(Event::Nothing),
                Ok(_) if fds.get(1).is_some_and(|fd| !fd.revents().is_empty()) => return Ok(Event::Closed),
                Ok(_) => return Ok(Event::Message),
            }
        }
    }
}

enum Event {
    Message,
    Nothing,
    Closed,
}

impl Wakeups for Uevents {
    fn wait(&mut self) -> Result<Wakeup, Error> {
        loop {
            if let Event::Closed = self.poll(None)? {
                return Ok(Wakeup::Stop);
            }
            if self.drain()? {
                break;
            }
        }
        let begin = Instant::now();
        while begin.elapsed() < PAUSE_WAIT_MAX {
            match self.poll(Some(PAUSE))? {
                Event::Message => self.drain()?,
                Event::Nothing => break,
                Event::Closed => return Ok(Wakeup::Stop),
            };
        }
        Ok(Wakeup::Look)
    }
}

/// `add@/devices/pci0000:00/0000:00:14.0/usb1/1-2` and the variables: a device below a root hub.
fn is_about_usb(message: &[u8]) -> bool {
    let path = message.split(|b| *b == 0).next().unwrap_or_default();
    path.windows(4).any(|part| part == b"/usb")
}

fn failed(error: Errno) -> Error {
    Error::Uevents(io::Error::from(error))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_paths_below_a_root_hub_count() {
        assert!(is_about_usb(b"add@/devices/pci0000:00/0000:00:14.0/usb1/1-2\0ACTION=add\0"));
        assert!(is_about_usb(b"bind@/devices/platform/x.usb/xhci-hcd.8.auto/usb1/1-1/1-1:1.0\0"));
        assert!(!is_about_usb(b"change@/devices/virtual/net/lo\0DEVPATH=/usb1\0"));
        assert!(!is_about_usb(b""));
    }

    #[test]
    fn the_wait_stops_when_the_reader_closes() {
        let (ours, theirs) = io::pipe().expect("a pipe");
        let mut uevents = Uevents::open().expect("a socket").until_closed(theirs.into());
        drop(ours);
        assert_eq!(uevents.wait().expect("a wakeup"), Wakeup::Stop);
    }
}
