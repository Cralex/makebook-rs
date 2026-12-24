/* The reader's code and data go below 0x08010000, where the builder's
   field table starts (as in Makebook's template); the book follows the
   table. */
MEMORY {
    ROM   (rx) : ORIGIN = 0x08000000, LENGTH = 0x10000
    TABLE (r)  : ORIGIN = 0x08010000, LENGTH = 0x400
    EWRAM (rw) : ORIGIN = 0x02000000, LENGTH = 256K
    IWRAM (rw) : ORIGIN = 0x03000000, LENGTH = 0x7000
}

ENTRY(__start)

SECTIONS {
    .text : {
        KEEP(*(.text.start))
        *(.text .text.*)
        . = ALIGN(4);
    } >ROM
    .rodata : {
        *(.rodata .rodata.*)
        . = ALIGN(4);
    } >ROM
    .data : {
        __data_start = .;
        *(.iwram .iwram.*)
        *(.data .data.*)
        . = ALIGN(4);
        __data_end = .;
    } >IWRAM AT>ROM
    __data_lma = LOADADDR(.data);
    .bss (NOLOAD) : {
        __bss_start = .;
        *(.bss .bss.*)
        *(COMMON)
        . = ALIGN(4);
        __bss_end = .;
    } >IWRAM
    .ewram (NOLOAD) : {
        __ewram_start = .;
        *(.ewram .ewram.*)
        . = ALIGN(4);
        __ewram_end = .;
    } >EWRAM
    .book_table : {
        KEEP(*(.book_table))
    } >TABLE
    /DISCARD/ : {
        *(.ARM.exidx .ARM.exidx.*)
        *(.ARM.extab .ARM.extab.*)
    }
}
