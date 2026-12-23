//! Windows: the waveIn functions of winmm. They convert to our format themselves.

use super::Microphone;
use crate::wire::{BLOCK, RATE};
use std::ptr::{null, null_mut, read_volatile};
use std::time::{Duration, Instant};

const DEFAULT: u32 = u32::MAX; // WAVE_MAPPER
const CALLBACK_EVENT: u32 = 0x5_0000;
const DONE: u32 = 1; // WHDR_DONE
const BUFFERS: usize = 8; // 160 ms, in case this thread is late
const PATIENCE: Duration = Duration::from_secs(2);

#[repr(C, packed)]
struct Format {
    tag: u16,
    channels: u16,
    rate: u32,
    bytes_per_second: u32,
    frame: u16,
    bits: u16,
    extra: u16,
}

#[repr(C)]
struct Header {
    data: *mut u8,
    length: u32,
    recorded: u32,
    user: usize,
    flags: u32,
    loops: u32,
    next: *mut Header,
    reserved: usize,
}

#[repr(C)]
struct Capabilities {
    manufacturer: u16,
    product: u16,
    version: u32,
    name: [u16; 32],
    formats: u32,
    channels: u16,
    reserved: u16,
}

type Handle = *mut core::ffi::c_void;

#[link(name = "winmm")]
unsafe extern "system" {
    fn waveInGetNumDevs() -> u32;
    fn waveInGetDevCapsW(device: usize, caps: *mut Capabilities, size: u32) -> u32;
    fn waveInOpen(wave: *mut Handle, device: u32, format: *const Format, call: usize, user: usize, flags: u32) -> u32;
    fn waveInPrepareHeader(wave: Handle, header: *mut Header, size: u32) -> u32;
    fn waveInUnprepareHeader(wave: Handle, header: *mut Header, size: u32) -> u32;
    fn waveInAddBuffer(wave: Handle, header: *mut Header, size: u32) -> u32;
    fn waveInStart(wave: Handle) -> u32;
    fn waveInReset(wave: Handle) -> u32;
    fn waveInClose(wave: Handle) -> u32;
    fn waveInGetErrorTextW(error: u32, text: *mut u16, length: u32) -> u32;
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn CreateEventW(security: *const u8, manual: i32, set: i32, name: *const u16) -> Handle;
    fn WaitForSingleObject(object: Handle, milliseconds: u32) -> u32;
    fn CloseHandle(object: Handle) -> i32;
}

const HEADER: u32 = size_of::<Header>() as u32;

fn text(wide: &[u16]) -> String {
    let end = wide.iter().position(|&c| c == 0).unwrap_or(wide.len());
    String::from_utf16_lossy(&wide[..end])
}

fn check(code: u32) -> Result<(), String> {
    if code == 0 {
        return Ok(());
    }
    let mut message = [0; 256];
    // SAFETY: the length is that of the buffer.
    unsafe { waveInGetErrorTextW(code, message.as_mut_ptr(), 256) };
    Err(format!("{} (error {code})", text(&message).trim()))
}

/// Windows cuts these names off after 31 characters.
fn device_name(device: u32) -> Option<String> {
    let mut caps =
        Capabilities { manufacturer: 0, product: 0, version: 0, name: [0; 32], formats: 0, channels: 0, reserved: 0 };
    // SAFETY: the size is that of the struct.
    let code = unsafe { waveInGetDevCapsW(device as usize, &mut caps, size_of::<Capabilities>() as u32) };
    (code == 0).then(|| text(&caps.name))
}

fn devices() -> Vec<String> {
    // SAFETY: no arguments, no state.
    let count = unsafe { waveInGetNumDevs() };
    (0..count).map(|device| device_name(device).unwrap_or_default()).collect()
}

pub fn list() -> Result<(), String> {
    for (number, name) in devices().iter().enumerate() {
        println!("{number}  {name}");
    }
    Ok(())
}

pub struct System {
    device: u32,
    name: String,
}

impl System {
    pub fn open(device: Option<&str>) -> Result<Self, String> {
        let devices = devices();
        if devices.is_empty() {
            return Err("this PC has no microphone".into());
        }
        let Some(wanted) = device else {
            return Ok(Self { device: DEFAULT, name: "the Windows default".into() });
        };
        let number = match wanted.parse::<usize>() {
            Ok(number) => (number < devices.len()).then_some(number),
            Err(_) => devices.iter().position(|name| name.to_lowercase().contains(&wanted.to_lowercase())),
        };
        let number = number.ok_or(format!("no microphone {wanted:?}; see hoerrohr --list"))?;
        Ok(Self { device: number as u32, name: devices[number].clone() })
    }
}

/// An open device. Dropping it closes the microphone before its buffers go.
struct Recorder {
    wave: Handle,
    event: Handle,
    headers: Vec<Header>,
    _audio: Vec<[u8; BLOCK]>,
}

impl Recorder {
    fn start(device: u32) -> Result<Self, String> {
        let format = Format {
            tag: 1, // PCM
            channels: 1,
            rate: RATE,
            bytes_per_second: RATE * 2,
            frame: 2,
            bits: 16,
            extra: 0,
        };
        let mut audio = vec![[0; BLOCK]; BUFFERS];
        let headers = audio
            .iter_mut()
            .map(|block| Header {
                data: block.as_mut_ptr(),
                length: BLOCK as u32,
                recorded: 0,
                user: 0,
                flags: 0,
                loops: 0,
                next: null_mut(),
                reserved: 0,
            })
            .collect();
        // SAFETY: an unnamed event that resets itself.
        let event = unsafe { CreateEventW(null(), 0, 0, null()) };
        let mut wave = null_mut();
        // SAFETY: all pointers are valid for the call; the event outlives the device.
        let opened = check(unsafe { waveInOpen(&mut wave, device, &format, event as usize, 0, CALLBACK_EVENT) });
        if let Err(why) = opened {
            // SAFETY: nothing uses the event yet.
            unsafe { CloseHandle(event) };
            return Err(why);
        }
        let mut this = Self { wave, event, headers, _audio: audio };
        for header in &mut this.headers {
            // SAFETY: neither vector grows or moves its contents before drop() has reset the device.
            unsafe {
                check(waveInPrepareHeader(wave, header, HEADER))?;
                check(waveInAddBuffer(wave, header, HEADER))?;
            }
        }
        // SAFETY: the device is open.
        check(unsafe { waveInStart(wave) })?;
        Ok(this)
    }
}

impl Drop for Recorder {
    fn drop(&mut self) {
        // SAFETY: the reset hands every buffer back, after which they may be freed.
        unsafe {
            waveInReset(self.wave);
            for header in &mut self.headers {
                waveInUnprepareHeader(self.wave, header, HEADER);
            }
            waveInClose(self.wave);
            CloseHandle(self.event);
        }
    }
}

impl Microphone for System {
    fn name(&self) -> String {
        self.name.clone()
    }

    fn record(&self, wanted: &dyn Fn() -> bool, send: &mut dyn FnMut(&[u8]) -> bool) -> Result<(), String> {
        let mut recorder = Recorder::start(self.device)?;
        let mut heard = Instant::now();
        let mut next = 0;
        while wanted() {
            let header: *mut Header = &mut recorder.headers[next];
            // SAFETY: the driver writes a header's fields only until it sets DONE, and its audio
            // only between waveInAddBuffer and DONE.
            unsafe {
                if read_volatile(&raw const (*header).flags) & DONE == 0 {
                    if heard.elapsed() > PATIENCE {
                        return Err("it sends no audio".into());
                    }
                    WaitForSingleObject(recorder.event, 20);
                    continue;
                }
                let block = std::slice::from_raw_parts((*header).data, (*header).recorded as usize);
                if !send(block) {
                    break;
                }
                check(waveInAddBuffer(recorder.wave, header, HEADER))?;
            }
            heard = Instant::now();
            next = (next + 1) % BUFFERS;
        }
        Ok(())
    }
}
