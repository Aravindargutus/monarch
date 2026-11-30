//! A minimal board support package for QEMU's virt machine: boot, PL011
//! UART, PSCI power-off, and exception vectors that report a crash.

use core::fmt::{self, Write};
use core::sync::atomic::{AtomicBool, Ordering};

core::arch::global_asm!(
    ".section .text.boot, \"ax\"",
    ".global _start",
    "_start:",
    "  ldr x0, =__stack_top",
    "  mov sp, x0",
    "  ldr x0, =__bss_start",
    "  ldr x1, =__bss_end",
    "0: cmp x0, x1",
    "  b.hs 1f",
    "  stp xzr, xzr, [x0], #16",
    "  b 0b",
    "1: ldr x0, =vectors",
    "  msr vbar_el1, x0",
    "  isb",
    "  bl bsp_main",
    "2: wfe",
    "  b 2b",
    "",
    ".section .text.vectors, \"ax\"",
    ".balign 2048",
    "vectors:",
    ".set n, 0",
    ".rept 16",
    "  .balign 128",
    "  mov x0, #n",
    "  b exception",
    "  .set n, n + 1",
    ".endr",
);

const UART: usize = 0x0900_0000;
const DR: usize = 0x00;
const FR: usize = 0x18;
const CR: usize = 0x30;
const FR_RXFE: u32 = 1 << 4;
const FR_TXFF: u32 = 1 << 5;

fn reg(offset: usize) -> *mut u32 {
    (UART + offset) as *mut u32
}

pub struct Pl011;

impl Pl011 {
    fn enable() {
        // SAFETY: the PL011 control register at its fixed virt address.
        unsafe { reg(CR).write_volatile(0x301) }; // UARTEN | TXE | RXE
    }

    pub fn put(byte: u8) {
        // SAFETY: PL011 flag and data registers at their fixed virt addresses.
        unsafe {
            while reg(FR).read_volatile() & FR_TXFF != 0 {}
            reg(DR).write_volatile(u32::from(byte));
        }
    }
}

impl monarch_test::target::Transport for Pl011 {
    fn write(&mut self, bytes: &[u8]) {
        // Plain load and store: exclusive accesses need the MMU on.
        if FAIL_NEXT_WRITE.load(Ordering::Relaxed) {
            FAIL_NEXT_WRITE.store(false, Ordering::Relaxed);
            panic!("the channel failed");
        }
        bytes.iter().copied().for_each(Pl011::put);
    }

    fn read_byte(&mut self) -> u8 {
        // SAFETY: PL011 flag and data registers at their fixed virt addresses.
        unsafe {
            while reg(FR).read_volatile() & FR_RXFE != 0 {}
            reg(DR).read_volatile() as u8
        }
    }

    fn end(&mut self) -> ! {
        power_off()
    }
}

/// PSCI SYSTEM_OFF; QEMU then exits.
/// Makes the next write to the channel panic, as a faulty driver would.
pub static FAIL_NEXT_WRITE: AtomicBool = AtomicBool::new(false);

pub fn power_off() -> ! {
    // SAFETY: a PSCI call through the hypervisor conduit QEMU's virt provides.
    unsafe { core::arch::asm!("hvc #0", in("x0") 0x8400_0008u64, options(noreturn)) }
}

/// Output of the code under test: a line that is not a protocol line.
pub struct Console;

impl Write for Console {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        s.bytes().for_each(Pl011::put);
        Ok(())
    }
}

#[macro_export]
macro_rules! out {
    ($($arg:tt)*) => {{
        let _ = core::fmt::Write::write_fmt(&mut $crate::bsp::Console, format_args!($($arg)*));
        let _ = core::fmt::Write::write_str(&mut $crate::bsp::Console, "\n");
    }};
}

static mut CHANNEL: Pl011 = Pl011;

#[unsafe(no_mangle)]
extern "C" fn bsp_main() -> ! {
    Pl011::enable();
    // SAFETY: the only reference to CHANNEL, taken once.
    let channel = unsafe { &mut *core::ptr::addr_of_mut!(CHANNEL) };
    monarch_test::target::run(channel)
}

#[unsafe(no_mangle)]
extern "C" fn exception(vector: u64) -> ! {
    let esr: u64;
    // SAFETY: reading the exception syndrome register at EL1.
    unsafe { core::arch::asm!("mrs {}, esr_el1", out(reg) esr) };
    monarch_test::target::report_crash(format_args!(
        "exception vector {vector}, ESR_EL1 {esr:#010x}"
    ))
}
