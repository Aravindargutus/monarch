/* QEMU virt: RAM at 0x4000_0000; the -kernel loader starts an ELF at its entry. */
ENTRY(_start)
MEMORY { RAM (rwx) : ORIGIN = 0x40080000, LENGTH = 64M }
SECTIONS {
    .text : { KEEP(*(.text.boot)) *(.text .text.*) } > RAM
    .rodata : { *(.rodata .rodata.*) } > RAM
    .data : { *(.data .data.*) } > RAM
    .bss (NOLOAD) : {
        . = ALIGN(16);
        __bss_start = .;
        *(.bss .bss.*) *(COMMON)
        . = ALIGN(16);
        __bss_end = .;
    } > RAM
    . = ALIGN(16);
    . += 0x40000;
    __stack_top = .;
}
