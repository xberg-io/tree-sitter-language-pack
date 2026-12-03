OUTPUT_FORMAT("elf64-x86-64")
ENTRY(_start)

MEMORY
{
  FLASH (rx)  : ORIGIN = 0x08000000, LENGTH = 512K
  RAM   (rwx) : ORIGIN = 0x20000000, LENGTH = 64K
}

PHDRS
{
  text PT_LOAD FLAGS(5);
  data PT_LOAD FLAGS(6);
}

SECTIONS
{
  .text : {
    *(.text*)
    _stext = ORIGIN(FLASH);
    _etext = _stext + 0x100;
  } > FLASH :text

  .data : {
    _sdata = _etext;
    *(.data*)
    _edata = _sdata + 0x40;
  } > RAM AT > FLASH :data

  .bss (NOLOAD) : {
    _sbss = _edata;
    *(.bss*)
    _ebss = _sbss + 0x40;
  } > RAM

  OVERLAY : NOCROSSREFS
  {
    .overlay1 { *(.ov1) }
    .overlay2 { *(.ov2) }
  } > RAM

  _stack_top = ORIGIN(RAM) + LENGTH(RAM);
}
