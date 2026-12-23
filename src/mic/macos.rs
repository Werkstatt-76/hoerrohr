//! macOS: an AudioQueue on the default input. It converts to our format itself.

use super::{Microphone, relay};
use crate::wire::{BLOCK, RATE};
use std::ffi::c_void;
use std::ptr::{null, null_mut};
use std::sync::mpsc::{self, Sender};
use std::time::Duration;

const LINEAR_PCM: u32 = u32::from_be_bytes(*b"lpcm");
const SIGNED_PACKED: u32 = 4 | 8;
const BUFFERS: usize = 8;

#[repr(C)]
struct Format {
    rate: f64,
    id: u32,
    flags: u32,
    bytes_per_packet: u32,
    frames_per_packet: u32,
    bytes_per_frame: u32,
    channels: u32,
    bits: u32,
    reserved: u32,
}

/// The start of AudioQueueBuffer; the rest is not used here.
#[repr(C)]
struct Buffer {
    capacity: u32,
    data: *mut c_void,
    size: u32,
}

type Queue = *mut c_void;
type Callback = extern "C" fn(*mut c_void, Queue, *mut Buffer, *const c_void, u32, *const c_void);

#[link(name = "AudioToolbox", kind = "framework")]
unsafe extern "C" {
    fn AudioQueueNewInput(
        format: *const Format,
        callback: Callback,
        user: *mut c_void,
        run_loop: *const c_void,
        mode: *const c_void,
        flags: u32,
        queue: *mut Queue,
    ) -> i32;
    fn AudioQueueAllocateBuffer(queue: Queue, size: u32, buffer: *mut *mut Buffer) -> i32;
    fn AudioQueueEnqueueBuffer(queue: Queue, buffer: *mut Buffer, count: u32, packets: *const c_void) -> i32;
    fn AudioQueueStart(queue: Queue, at: *const c_void) -> i32;
    fn AudioQueueDispose(queue: Queue, immediately: u8) -> i32;
}

fn check(status: i32) -> Result<(), String> {
    if status == 0 { Ok(()) } else { Err(format!("AudioQueue error {status}")) }
}

extern "C" fn recorded(
    user: *mut c_void,
    queue: Queue,
    buffer: *mut Buffer,
    _: *const c_void,
    _: u32,
    _: *const c_void,
) {
    // SAFETY: `user` is the Sender in Recorder, which outlives the queue; the buffer is ours
    // until it is enqueued again.
    unsafe {
        let blocks = &*user.cast::<Sender<Vec<u8>>>();
        let audio = std::slice::from_raw_parts((*buffer).data.cast::<u8>(), (*buffer).size as usize);
        let _ = blocks.send(audio.to_vec());
        AudioQueueEnqueueBuffer(queue, buffer, 0, null());
    }
}

/// The queue goes first when this is dropped, then the sender its callback uses.
struct Recorder {
    queue: Queue,
    sender: *mut Sender<Vec<u8>>,
}

impl Drop for Recorder {
    fn drop(&mut self) {
        // SAFETY: an immediate dispose is synchronous, so no callback runs after it.
        unsafe {
            if !self.queue.is_null() {
                AudioQueueDispose(self.queue, 1);
            }
            drop(Box::from_raw(self.sender));
        }
    }
}

pub struct System;

impl System {
    pub fn open(device: Option<&str>) -> Result<Self, String> {
        match device {
            None => Ok(Self),
            Some(_) => Err("on a Mac, choose the microphone in System Settings > Sound > Input".into()),
        }
    }
}

impl Microphone for System {
    fn name(&self) -> String {
        "the input chosen in System Settings".into()
    }

    fn record(&self, wanted: &dyn Fn() -> bool, send: &mut dyn FnMut(&[u8]) -> bool) -> Result<(), String> {
        let format = Format {
            rate: f64::from(RATE),
            id: LINEAR_PCM,
            flags: SIGNED_PACKED,
            bytes_per_packet: 2,
            frames_per_packet: 1,
            bytes_per_frame: 2,
            channels: 1,
            bits: 16,
            reserved: 0,
        };
        let (sender, blocks) = mpsc::channel();
        let mut recorder = Recorder { queue: null_mut(), sender: Box::into_raw(Box::new(sender)) };
        // SAFETY: all pointers are valid, and `recorder` disposes of the queue on every way out.
        unsafe {
            let user = recorder.sender.cast();
            check(AudioQueueNewInput(&format, recorded, user, null(), null(), 0, &mut recorder.queue))?;
            for _ in 0..BUFFERS {
                let mut buffer = null_mut();
                check(AudioQueueAllocateBuffer(recorder.queue, BLOCK as u32, &mut buffer))?;
                check(AudioQueueEnqueueBuffer(recorder.queue, buffer, 0, null()))?;
            }
            check(AudioQueueStart(recorder.queue, null()))?;
        }
        relay(&blocks, Duration::from_secs(5), wanted, send)
    }
}

pub fn list() -> Result<(), String> {
    println!("Hoerrohr uses the input chosen in System Settings > Sound > Input.");
    Ok(())
}
