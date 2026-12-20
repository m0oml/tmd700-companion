//! Byte transport under the panel link. The real one is a Linux serial port; tests use [`crate::sim::SimBody`].

use std::io;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::time::{Duration, Instant};

pub trait Transport {
    fn write_all(&mut self, data: &[u8]) -> io::Result<()>;
    /// Read up to `buf.len()` bytes, waiting at most `timeout`. Returns 0 on timeout.
    fn read(&mut self, buf: &mut [u8], timeout: Duration) -> io::Result<usize>;
    /// Time since the transport was opened (virtual time in the simulator).
    fn now(&self) -> Duration;
    fn sleep(&mut self, d: Duration);
}

/// A real serial port, raw 8N1, no flow control, no echo. Opened read/write.
pub struct SerialTransport {
    fd: OwnedFd,
    start: Instant,
}

impl SerialTransport {
    pub fn open(path: &str, baud: u32) -> io::Result<Self> {
        Self::open_rs232(path, baud, false)
    }

    /// Like [`open`](Self::open), with optional RTS/CTS hardware flow control (for the RS-232 COM port).
    pub fn open_rs232(path: &str, baud: u32, rtscts: bool) -> io::Result<Self> {
        let speed = match baud {
            9600 => libc::B9600,
            19200 => libc::B19200,
            38400 => libc::B38400,
            57600 => libc::B57600,
            115200 => libc::B115200,
            _ => {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "unsupported baud rate",
                ))
            }
        };
        let c = std::ffi::CString::new(path).map_err(|_| io::ErrorKind::InvalidInput)?;
        // SAFETY: plain libc calls on a descriptor we own; the termios struct is zeroed before use.
        unsafe {
            let raw = libc::open(c.as_ptr(), libc::O_RDWR | libc::O_NOCTTY | libc::O_NONBLOCK);
            if raw < 0 {
                return Err(io::Error::last_os_error());
            }
            let fd = OwnedFd::from_raw_fd(raw);
            let mut t: libc::termios = std::mem::zeroed();
            if libc::tcgetattr(fd.as_raw_fd(), &mut t) != 0 {
                return Err(io::Error::last_os_error());
            }
            libc::cfmakeraw(&mut t);
            t.c_cflag |= libc::CLOCAL | libc::CREAD | libc::CS8;
            t.c_cflag &= !(libc::PARENB | libc::CSTOPB | libc::CRTSCTS);
            if rtscts {
                t.c_cflag |= libc::CRTSCTS;
            }
            libc::cfsetispeed(&mut t, speed);
            libc::cfsetospeed(&mut t, speed);
            t.c_cc[libc::VMIN] = 0;
            t.c_cc[libc::VTIME] = 0;
            if libc::tcsetattr(fd.as_raw_fd(), libc::TCSANOW, &t) != 0 {
                return Err(io::Error::last_os_error());
            }
            libc::tcflush(fd.as_raw_fd(), libc::TCIOFLUSH);
            Ok(SerialTransport {
                fd,
                start: Instant::now(),
            })
        }
    }
}

impl Transport for SerialTransport {
    fn write_all(&mut self, data: &[u8]) -> io::Result<()> {
        let mut off = 0;
        while off < data.len() {
            // SAFETY: writing from a valid slice to our own descriptor.
            let n = unsafe {
                libc::write(
                    self.fd.as_raw_fd(),
                    data[off..].as_ptr().cast(),
                    data.len() - off,
                )
            };
            if n < 0 {
                let e = io::Error::last_os_error();
                if e.kind() == io::ErrorKind::WouldBlock {
                    std::thread::sleep(Duration::from_millis(1));
                    continue;
                }
                return Err(e);
            }
            off += n as usize;
        }
        Ok(())
    }

    fn read(&mut self, buf: &mut [u8], timeout: Duration) -> io::Result<usize> {
        let mut p = libc::pollfd {
            fd: self.fd.as_raw_fd(),
            events: libc::POLLIN,
            revents: 0,
        };
        // SAFETY: poll on one valid pollfd, then read into a valid buffer.
        unsafe {
            let r = libc::poll(&mut p, 1, timeout.as_millis().min(i32::MAX as u128) as i32);
            if r < 0 {
                let e = io::Error::last_os_error();
                return if e.kind() == io::ErrorKind::Interrupted {
                    Ok(0)
                } else {
                    Err(e)
                };
            }
            if r == 0 {
                return Ok(0);
            }
            let n = libc::read(self.fd.as_raw_fd(), buf.as_mut_ptr().cast(), buf.len());
            if n < 0 {
                let e = io::Error::last_os_error();
                return if e.kind() == io::ErrorKind::WouldBlock {
                    Ok(0)
                } else {
                    Err(e)
                };
            }
            Ok(n as usize)
        }
    }

    fn now(&self) -> Duration {
        self.start.elapsed()
    }

    fn sleep(&mut self, d: Duration) {
        std::thread::sleep(d);
    }
}
