; Classic BASIC. Line numbers are the program's labels: a numbered statement defines one and
; GOTO/GOSUB reference it. DIM declares an array variable and a LET target is a use of one. A FOR
; loop variable, INPUT target and PRINT operand are not tagged: the loop variable is a binding,
; not a definition. The vendored query tagged the FOR loop variable and every LET target as
; definitions, which repeats a variable once per assignment.

(line_number_statement
  line_number: (number) @name) @definition.label

(goto_statement
  target: (line_number) @name) @reference.label

(gosub_statement
  target: (line_number) @name) @reference.label

(dim_statement
  (array_declaration
    (identifier) @name)) @definition.variable

(let_statement
  variable: (identifier) @name) @reference.variable
