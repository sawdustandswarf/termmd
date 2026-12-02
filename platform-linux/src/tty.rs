//! The controlling terminal in raw mode, for a command that asks its
//! terminal something and reads the answer (`termmd ask`).

use std::fs::{File, OpenOptions};
use std::io::{self, Read, Write};
use std::os::fd::AsRawFd;

use crate::sys::ffi;

/// `/dev/tty` with line editing and echo off, reads waiting at most a tenth
/// of a second; as it was again when dropped.
#[derive(Debug)]
pub struct RawTty {
    file: File,
    saved: Saved,
}

/// The settings to put back.
struct Saved(ffi::kernel_termios);

impl std::fmt::Debug for Saved {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Saved")
    }
}

impl RawTty {
    pub fn open() -> io::Result<RawTty> {
        let file = OpenOptions::new().read(true).write(true).open("/dev/tty")?;
        let fd = file.as_raw_fd();
        let mut tio = ffi::kernel_termios::default();
        // SAFETY: TCGETS writes one kernel termios into `tio`.
        if unsafe { ffi::ioctl(fd, ffi::TCGETS, &mut tio) } < 0 {
            return Err(io::Error::last_os_error());
        }
        let saved = Saved(tio);
        tio.c_lflag &= !(ffi::ICANON | ffi::ECHO);
        tio.c_cc[ffi::VMIN] = 0;
        tio.c_cc[ffi::VTIME] = 1;
        // SAFETY: TCSETS reads one kernel termios from `tio`.
        if unsafe { ffi::ioctl(fd, ffi::TCSETS, &tio) } < 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(RawTty { file, saved })
    }

    pub fn write_all(&mut self, bytes: &[u8]) -> io::Result<()> {
        self.file.write_all(bytes)?;
        self.file.flush()
    }

    /// What has arrived, waiting at most a tenth of a second: 0 bytes if
    /// nothing did.
    pub fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        match self.file.read(buf) {
            Err(e) if e.kind() == io::ErrorKind::Interrupted => Ok(0),
            r => r,
        }
    }
}

impl Drop for RawTty {
    fn drop(&mut self) {
        // SAFETY: TCSETS reads one kernel termios, the one read at open.
        unsafe { ffi::ioctl(self.file.as_raw_fd(), ffi::TCSETS, &self.saved.0) };
    }
}
