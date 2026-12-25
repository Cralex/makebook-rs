//! The makebook GBA reader.
//!
//! Hardware only: start-up, the screen, buttons, sound and the save.
//! Everything else is in `makebook-reader-core`, which is tested on a
//! computer.

#![no_std]
#![no_main]

use core::mem::MaybeUninit;
use core::ptr::{addr_of_mut, read_volatile, write_volatile};

use makebook_reader_core::book::{MARKER, TABLE};
use makebook_reader_core::draw::Frame;
use makebook_reader_core::music::{Player, SAMPLES, TIMER_PERIOD};
use makebook_reader_core::text::Text;
use makebook_reader_core::ui::{Reader, SCREEN_H, SCREEN_W, STATE_LEN};
use makebook_reader_core::Book;

// Start-up, in ARM code as the GBA starts in ARM state. The cartridge
// header (0x04–0xBF) is filled in by gbafix and the builder.
core::arch::global_asm!(
    r#"
    .section .text.start, "ax"
    .arm
    .global __start
__start:
    b 1f
    .space 0xC0 - 4
1:
    mov r0, #0x12           @ IRQ mode: its stack
    msr cpsr_c, r0
    ldr sp, =0x03007FA0
    mov r0, #0x1F           @ system mode: the main stack
    msr cpsr_c, r0
    ldr sp, =0x03007F00
    ldr r0, =__data_lma     @ copy IWRAM data from ROM
    ldr r1, =__data_start
    ldr r2, =__data_end
2:  cmp r1, r2
    ldrlo r3, [r0], #4
    strlo r3, [r1], #4
    blo 2b
    mov r3, #0
    ldr r1, =__bss_start    @ zero IWRAM and EWRAM variables
    ldr r2, =__bss_end
3:  cmp r1, r2
    strlo r3, [r1], #4
    blo 3b
    ldr r1, =__ewram_start
    ldr r2, =__ewram_end
4:  cmp r1, r2
    strlo r3, [r1], #4
    blo 4b
    ldr r0, =irq_handler
    ldr r1, =0x03007FFC
    str r0, [r1]
    ldr r0, =main
    bx r0
    .ltorg

    @ Acknowledge interrupts, and tell the BIOS (for VBlankIntrWait).
    @ At vertical blank, run the sound (audio_vblank) in system mode on the
    @ main stack, as the IRQ stack is small; interrupts stay off. The BIOS
    @ has saved r0-r3, r12 and lr.
    .global irq_handler
irq_handler:
    mov r2, #0x04000000
    add r2, r2, #0x200
    ldr r1, [r2]            @ IE | IF << 16
    and r0, r1, r1, lsr #16
    strh r0, [r2, #2]
    ldr r1, =0x03007FF8
    ldrh r3, [r1]
    orr r3, r3, r0
    strh r3, [r1]
    tst r0, #1
    bxeq lr
    mrs r3, spsr
    stmfd sp!, {{r3, lr}}
    mov r3, #0x9F           @ system mode, IRQ off
    msr cpsr_c, r3
    stmfd sp!, {{r4, lr}}     @ r4 keeps the stack 8-byte aligned
    ldr r3, =audio_vblank
    mov lr, pc
    bx r3
    ldmfd sp!, {{r4, lr}}
    mov r3, #0x92           @ IRQ mode, IRQ off
    msr cpsr_c, r3
    ldmfd sp!, {{r3, lr}}
    msr spsr_fsxc, r3
    bx lr
    .ltorg
"#
);

/// The field table the builder fills in, with what it leaves as it is.
#[unsafe(link_section = ".book_table")]
#[used]
static BOOK_TABLE: [u8; 0x400] = book_table();

const fn book_table() -> [u8; 0x400] {
    let mut t = [0u8; 0x400];
    let fields: [(usize, u32); 5] = [
        (0x08, 12),          // line height
        (0x2C, 0x0801_0100), // title
        (0x30, 0x0801_0200), // author
        (0x40, 16),          // lines per lookup entry
        (0x38, 0),           // no lines
    ];
    let mut i = 0;
    while i < fields.len() {
        let (at, v) = fields[i];
        let b = v.to_le_bytes();
        t[at] = b[0];
        t[at + 1] = b[1];
        t[at + 2] = b[2];
        t[at + 3] = b[3];
        i += 1;
    }
    let m = MARKER_AT - TABLE;
    let mut j = 0;
    while j < MARKER.len() {
        t[m + j] = MARKER[j];
        j += 1;
    }
    t
}

use makebook_reader_core::book::MARKER_AT;

/// Tells emulators and flash carts the save is 32 KB of SRAM.
#[used]
static SAVE_TYPE: [u8; 12] = *b"SRAM_V113\0\0\0";

/// The text cache, in EWRAM, zeroed at start-up (a valid empty `Text`).
#[unsafe(link_section = ".ewram")]
static mut TEXT: MaybeUninit<Text> = MaybeUninit::uninit();

/// The music player, run from the vertical blank interrupt; the main loop
/// changes it only with interrupts off.
#[unsafe(link_section = ".iwram")]
static mut PLAYER: Player<'static> = Player::new();

/// Two frames of samples, played by DMA one after the other.
#[repr(C, align(4))]
struct Samples([i8; 2 * SAMPLES]);

#[unsafe(link_section = ".iwram")]
static mut SAMPLES_BUF: Samples = Samples([0; 2 * SAMPLES]);

/// Whether the sound is set up (books with songs), and which half of the
/// buffer the DMA is playing; the other is mixed.
#[unsafe(link_section = ".iwram")]
static mut SOUND_ON: bool = false;
#[unsafe(link_section = ".iwram")]
static mut SOUND_STARTED: bool = false;
#[unsafe(link_section = ".iwram")]
static mut PLAYING_HALF: usize = 0;

const DISPCNT: *mut u16 = 0x0400_0000 as *mut u16;
const SOUNDCNT_H: *mut u16 = 0x0400_0082 as *mut u16;
const SOUNDCNT_X: *mut u16 = 0x0400_0084 as *mut u16;
const FIFO_A: u32 = 0x0400_00A0;
const DMA1SAD: *mut u32 = 0x0400_00BC as *mut u32;
const DMA1DAD: *mut u32 = 0x0400_00C0 as *mut u32;
const DMA1CNT_H: *mut u16 = 0x0400_00C6 as *mut u16;
const TM0CNT_L: *mut u16 = 0x0400_0100 as *mut u16;
const TM0CNT_H: *mut u16 = 0x0400_0102 as *mut u16;
/// Direct sound A at full volume, to both speakers, on timer 0; and the
/// bit that empties its FIFO.
const SOUND_A: u16 = 0x0304;
const FIFO_A_RESET: u16 = 0x0800;
/// DMA on: repeat, 32-bit, at the FIFO's request, to a fixed address.
const DMA_SOUND: u16 = 0xB640;
const DISPSTAT: *mut u16 = 0x0400_0004 as *mut u16;
const KEYINPUT: *const u16 = 0x0400_0130 as *const u16;
const IE: *mut u16 = 0x0400_0200 as *mut u16;
const WAITCNT: *mut u16 = 0x0400_0204 as *mut u16;
const IME: *mut u16 = 0x0400_0208 as *mut u16;
const VRAM: *mut u16 = 0x0600_0000 as *mut u16;
const SRAM: *mut u8 = 0x0E00_0000 as *mut u8;
/// Where in the save the reader's state goes.
const STATE_AT: usize = 0;
/// Frames to wait after a change before saving it.
const SAVE_DELAY: u32 = 90;

/// Each frame (vertical blank), with interrupts off: keep the DMA playing
/// the halves of the buffer in turn, step the song and mix the next frame.
///
/// A frame is exactly 304 samples, so the DMA finishes the second half at
/// a vertical blank; it is then started again at the first, and the FIFO
/// emptied of what it had read past the end.
#[unsafe(no_mangle)]
extern "C" fn audio_vblank() {
    // SAFETY: only this interrupt handler and the main loop (with
    // interrupts off) touch these statics; the registers are the sound's.
    unsafe {
        if !SOUND_ON {
            return;
        }
        let buf = addr_of_mut!(SAMPLES_BUF.0) as *mut i8;
        if !SOUND_STARTED || PLAYING_HALF == 1 {
            write_volatile(DMA1CNT_H, 0);
            write_volatile(SOUNDCNT_H, SOUND_A | FIFO_A_RESET);
            write_volatile(DMA1SAD, buf as u32);
            write_volatile(DMA1DAD, FIFO_A);
            write_volatile(DMA1CNT_H, DMA_SOUND);
            if !SOUND_STARTED {
                write_volatile(TM0CNT_L, (65536 - TIMER_PERIOD) as u16);
                write_volatile(TM0CNT_H, 0x80);
                SOUND_STARTED = true;
            }
            PLAYING_HALF = 0;
        } else {
            PLAYING_HALF = 1;
        }
        let player = &mut *addr_of_mut!(PLAYER);
        player.frame();
        let next = &mut *(buf.add(SAMPLES * (1 - PLAYING_HALF)) as *mut [i8; SAMPLES]);
        player.mix(next);
    }
}

/// Run `f` on the player with interrupts off.
fn with_player<T>(f: impl FnOnce(&mut Player<'static>) -> T) -> T {
    // SAFETY: with IME off the interrupt handler can't run, so this is the
    // only reference to PLAYER.
    unsafe {
        write_volatile(IME, 0);
        let r = f(&mut *addr_of_mut!(PLAYER));
        write_volatile(IME, 1);
        r
    }
}

fn wait_vblank() {
    // SAFETY: BIOS VBlankIntrWait; interrupts are set up in `main`.
    unsafe { core::arch::asm!("swi 0x05", out("r0") _, out("r1") _, out("r2") _, out("r3") _, out("r12") _) };
}

fn read_state() -> [u8; STATE_LEN] {
    let mut s = [0u8; STATE_LEN];
    for (i, b) in s.iter_mut().enumerate() {
        // SAFETY: SRAM is read a byte at a time.
        *b = unsafe { read_volatile(SRAM.add(STATE_AT + i)) };
    }
    s
}

fn write_state(s: &[u8; STATE_LEN]) {
    for (i, &b) in s.iter().enumerate() {
        // SAFETY: SRAM is written a byte at a time.
        unsafe { write_volatile(SRAM.add(STATE_AT + i), b) };
    }
}

#[unsafe(no_mangle)]
extern "C" fn main() -> ! {
    // SAFETY: memory-mapped registers; the ROM is mapped at 0x08000000 (32
    // MB, of which the book is a part); TEXT is zeroed and used only here.
    let (book, text, frame) = unsafe {
        write_volatile(WAITCNT, 0x4317); // faster ROM access, prefetch on
        write_volatile(DISPCNT, 0x0403); // mode 3, background 2
        write_volatile(DISPSTAT, 1 << 3); // vblank interrupt
        write_volatile(IE, 1);
        write_volatile(IME, 1);
        let rom: &'static [u8] = core::slice::from_raw_parts(0x0800_0000 as *const u8, 32 << 20);
        if Book::new(rom).song_count() > 0 {
            write_volatile(SOUNDCNT_X, 0x80); // sound on
            write_volatile(SOUNDCNT_H, SOUND_A | FIFO_A_RESET);
            *addr_of_mut!(SOUND_ON) = true;
        }
        let text = (*addr_of_mut!(TEXT)).assume_init_mut();
        let px = core::slice::from_raw_parts_mut(VRAM, (SCREEN_W * SCREEN_H) as usize);
        (Book::new(rom), text, Frame { px, stride: SCREEN_W as usize, width: SCREEN_W, height: SCREEN_H })
    };
    let mut frame = frame;
    let mut reader = Reader::new(book, text);
    reader.restore(&read_state());
    let mut saved = reader.state();
    let mut unsaved_for = 0;
    let mut previous = 0u16;
    let mut cue = reader.cue();
    reader.draw(&mut frame);
    loop {
        wait_vblank();
        // SAFETY: reading a register.
        let held = !unsafe { read_volatile(KEYINPUT) } & 0x3FF;
        let pressed = held & !previous;
        previous = held;
        let redraw = reader.tick(pressed, held);
        // Music, before drawing, so a song starts with its screen.
        let now = reader.cue();
        let volume = reader.volume();
        let ended = with_player(|p| {
            if now.serial != cue.serial {
                match now.song {
                    Some(n) => p.play_song(&book, n, now.looping),
                    None => p.stop(),
                }
            }
            p.set_volume(volume);
            p.take_ended()
        });
        if now.serial != cue.serial {
            cue = now;
        } else if ended {
            reader.song_ended();
        }
        if redraw {
            reader.draw(&mut frame);
        }
        let state = reader.state();
        if state != saved {
            unsaved_for += 1;
            if unsaved_for >= SAVE_DELAY {
                write_state(&state);
                saved = state;
                unsaved_for = 0;
            }
        } else {
            unsaved_for = 0;
        }
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}
