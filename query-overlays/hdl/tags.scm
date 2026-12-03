; nand2tetris HDL: a CHIP declares a module, and its IN/OUT pins are the fields of that
; module's interface. A bus pin such as `in[16]` is named by its identifier child.

(chip_definition
  name: (identifier) @name) @definition.module

(in_section
  input_pin_name: (identifier) @name) @definition.field

(in_section
  input_pin_name: (bus_identifier
    (identifier) @name)) @definition.field

(out_section
  output_pin_name: (identifier) @name) @definition.field

(out_section
  output_pin_name: (bus_identifier
    (identifier) @name)) @definition.field

; `Nand(...)` instantiates a chip.
(part
  chip_name: (identifier) @name) @reference.module

; `BUILTIN Nand;` names the simulator implementation a chip delegates to.
(builtin_body
  chip_name: (identifier) @name) @reference.module

; `a=out` names a pin of the instantiated part.
(connection
  part_pin: (identifier) @name) @reference.variable

; The other side of a connection names a pin or internal signal of this chip.
(connection
  chip_pin: (identifier) @name) @reference.variable

(connection
  chip_pin: (bus_identifier
    (identifier) @name)) @reference.variable

; CLOCKED lists the pins driven by the clock, already declared in IN or OUT.
(clocked_body
  (identifier) @name) @reference.variable
