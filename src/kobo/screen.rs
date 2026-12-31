//! The screen: an area of memory, then a command asking the e-ink to follow it.

use super::Version;
use crate::ink::{Grey, Mode, Zone};
use std::fs::File;
use std::io;
use std::os::fd::AsRawFd;

/// Code of a kernel `ioctl` command: direction, size, family "F", number.
const fn command_code(direction: u32, size: usize, number_label: u32) -> u32 {
    (direction << 30) | ((size as u32) << 16) | ((b'F' as u32) << 8) | number_label
}
const WRITE: u32 = 1;
const READ_WRITE: u32 = 3;
const READ_VARIABLE: u32 = 0x4600;
const READ_FIXED: u32 = 0x4602;

#[repr(C)]
struct Variable {
    xres: u32,
    yres: u32,
    xres_virtual: u32,
    yres_virtual: u32,
    xoffset: u32,
    yoffset: u32,
    bits: u32,
    rest: [u32; 33],
}

#[repr(C)]
struct FixedInfo {
    id: [u8; 16],
    memory: libc::c_ulong,
    memory_size: u32,
    kind: [u32; 3],
    step: [u16; 3],
    bytes_per_line: u32,
    mmio: libc::c_ulong,
    mmio_size: u32,
    acceleration: u32,
    rest: [u16; 3],
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Rect {
    top: u32,
    left: u32,
    width: u32,
    height: u32,
}

#[repr(C)]
struct Update1 {
    zone: Rect,
    waveform: u32,
    flash: u32,
    bookmark: u32,
    temperature: i32,
    options: u32,
    // Second buffer, unused.
    address: libc::c_ulong,
    physical: u32,
    dimensions: [u32; 2],
    zone2: Rect,
}

#[repr(C)]
struct Update2 {
    zone: Rect,
    waveform: u32,
    flash: u32,
    bookmark: u32,
    temperature: i32,
    options: u32,
    dither_mode: i32,
    bit: i32,
    physical: u32,
    dimensions: [u32; 2],
    zone2: Rect,
}

#[repr(C)]
struct Wait2 {
    bookmark: u32,
    collision: u32,
}

// One byte out of place and the kernel would refuse the command.
#[cfg(target_arch = "arm")]
const _: () = {
    assert!(size_of::<Variable>() == 160 && size_of::<FixedInfo>() == 68);
    assert!(command_code(WRITE, size_of::<Update1>(), 0x2E) == 0x4044_462E);
    assert!(command_code(WRITE, size_of::<Update2>(), 0x2E) == 0x4048_462E);
};

const AMBIENT_TEMPERATURE: i32 = 0x1000;
const WAVEFORM_FAST: u32 = 1; // DU
const WAVEFORM_FULL: u32 = 2; // GC16
const WAVEFORM_TEXT: u32 = 6; // GLR16, version 378 only
const WAVEFORM_AUTO: u32 = 0x101; // the controller chooses depending on the image

fn waveform(m: Mode, v: Version) -> u32 {
    match (m, v) {
        (Mode::Fast, _) => WAVEFORM_FAST,
        (Mode::Full, _) => WAVEFORM_FULL,
        (Mode::Text, Version::Two) => WAVEFORM_TEXT,
        (Mode::Text, Version::One) | (Mode::Interface, _) => WAVEFORM_AUTO,
    }
}

pub struct Screen {
    version: Version,
    file_path: File,
    memory: *mut u8,
    memory_size: usize,
    var: Variable,
    per_line: usize,
    bookmark: u32,
}

impl std::fmt::Debug for Screen {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        let v = &self.var;
        write!(f, "screen {}x{}, {} bits, {} bytes per line", v.xres, v.yres, v.bits, self.per_line)
    }
}

/// SAFETY: `value` must have the shape expected by `code`.
unsafe fn ioctl<T>(f: &File, code: u32, value: *mut T) -> io::Result<()> {
    if unsafe { libc::ioctl(f.as_raw_fd(), code as _, value) } < 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

impl Screen {
    /// `any_size`: accept a screen other than the Aura H2O 2's.
    pub fn open(version: Version, any_size: bool) -> io::Result<Self> {
        let file_path = File::options().read(true).write(true).open("/dev/fb0")?;
        // SAFETY: only integers, zero is a valid value.
        let (mut var, mut fixed_info): (Variable, FixedInfo) = unsafe { std::mem::zeroed() };
        // SAFETY: both structures follow `linux/fb.h`.
        unsafe {
            ioctl(&file_path, READ_VARIABLE, &mut var)?;
            ioctl(&file_path, READ_FIXED, &mut fixed_info)?;
        }
        let per_line = fixed_info.bytes_per_line as usize;
        let memory_size = fixed_info.memory_size as usize;
        let bytes = var.bits as usize / 8;
        let expected = any_size && var.xres > 0 && var.xres < var.yres || (var.xres, var.yres) == (1080, 1440);
        if !expected || !matches!(var.bits, 8 | 16 | 32) {
            return Err(io::Error::other(format!("unexpected screen: {}x{}, {} bits", var.xres, var.yres, var.bits)));
        }
        let start = var.yoffset as usize * per_line + var.xoffset as usize * bytes;
        if per_line < var.xres as usize * bytes || start + per_line * var.yres as usize > memory_size {
            return Err(io::Error::other("screen memory too small"));
        }
        // SAFETY: the size comes from the kernel, and the result is checked.
        let memory = unsafe {
            libc::mmap(
                std::ptr::null_mut(),
                memory_size,
                libc::PROT_READ | libc::PROT_WRITE,
                libc::MAP_SHARED,
                file_path.as_raw_fd(),
                0,
            )
        };
        if memory == libc::MAP_FAILED {
            return Err(io::Error::last_os_error());
        }
        Ok(Screen { version, file_path, memory: memory.cast(), memory_size, var, per_line, bookmark: 0 })
    }

    pub fn size(&self) -> (u32, u32) {
        (self.var.xres, self.var.yres)
    }

    pub fn show(&mut self, image: &[Grey], zones: &[(Zone, Mode)]) -> io::Result<()> {
        let bytes = self.var.bits as usize / 8;
        let start = self.var.yoffset as usize * self.per_line + self.var.xoffset as usize * bytes;
        for (z, mode) in zones {
            // SAFETY: the area fits in the screen, which `open` checked to fit in the memory.
            let memory = unsafe { std::slice::from_raw_parts_mut(self.memory, self.memory_size) };
            for y in z.y as usize..(z.y + z.h) as usize {
                let source = &image[y * self.var.xres as usize + z.x as usize..][..z.l as usize];
                let target_name =
                    &mut memory[start + y * self.per_line + z.x as usize * bytes..][..z.l as usize * bytes];
                copier(source, target_name, bytes);
            }
            self.send_update(*z, *mode)?;
        }
        Ok(())
    }

    fn send_update(&mut self, z: Zone, mode: Mode) -> io::Result<()> {
        self.bookmark = self.bookmark.wrapping_add(1).max(1);
        let zone = Rect { top: z.y, left: z.x, width: z.l, height: z.h };
        let (waveform, flash, bookmark) = (waveform(mode, self.version), (mode == Mode::Full) as u32, self.bookmark);
        let (temperature, dimensions, zone2) = (AMBIENT_TEMPERATURE, [0; 2], Rect::default());
        // SAFETY: the shape of each update is checked at compile time.
        unsafe {
            match self.version {
                Version::One => {
                    let mut e = Update1 {
                        zone,
                        waveform,
                        flash,
                        bookmark,
                        temperature,
                        options: 0,
                        address: 0,
                        physical: 0,
                        dimensions,
                        zone2,
                    };
                    ioctl(&self.file_path, command_code(WRITE, size_of::<Update1>(), 0x2E), &mut e)
                }
                Version::Two => {
                    let mut e = Update2 {
                        zone,
                        waveform,
                        flash,
                        bookmark,
                        temperature,
                        options: 0,
                        dither_mode: 0,
                        bit: 0,
                        physical: 0,
                        dimensions,
                        zone2,
                    };
                    ioctl(&self.file_path, command_code(WRITE, size_of::<Update2>(), 0x2E), &mut e)
                }
            }
        }
    }

    /// Waits for the last update to be displayed: the screen must be done before sleeping.
    pub fn finish(&mut self) {
        if self.bookmark == 0 {
            return;
        }
        // SAFETY: an integer, or the two-integer structure of the second version.
        let r = unsafe {
            match self.version {
                Version::One => ioctl(&self.file_path, command_code(WRITE, 4, 0x2F), &mut self.bookmark),
                Version::Two => {
                    let mut a = Wait2 { bookmark: self.bookmark, collision: 0 };
                    ioctl(&self.file_path, command_code(READ_WRITE, size_of::<Wait2>(), 0x2F), &mut a)
                }
            }
        };
        if let Err(e) = r {
            eprintln!("Waiting for the screen: {e}");
            std::thread::sleep(std::time::Duration::from_millis(800));
        }
    }
}

impl Drop for Screen {
    fn drop(&mut self) {
        // SAFETY: same address and same size as when opening.
        unsafe { libc::munmap(self.memory.cast(), self.memory_size) };
    }
}

fn copier(source: &[Grey], target_name: &mut [u8], bytes: usize) {
    match bytes {
        1 => source.iter().zip(target_name).for_each(|(s, c)| *c = s.0),
        2 => {
            for (s, c) in source.iter().zip(target_name.chunks_exact_mut(2)) {
                let g = s.0 as u16;
                c.copy_from_slice(&((g >> 3) << 11 | (g >> 2) << 5 | g >> 3).to_ne_bytes());
            }
        }
        _ => {
            for (s, c) in source.iter().zip(target_name.chunks_exact_mut(4)) {
                c.copy_from_slice(&[s.0, s.0, s.0, 255]);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pixels() {
        let mut c = [0; 4];
        copier(&[Grey(255), Grey(0)], &mut c, 2);
        assert_eq!(c, [255, 255, 0, 0]);
        copier(&[Grey(80)], &mut c, 4);
        assert_eq!(c, [80, 80, 80, 255]);
    }
}
