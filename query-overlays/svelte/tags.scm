; Snippets are the named declarations of Svelte markup. A tag named with a capital letter
; (`<Badge />`) instantiates a component. `{@render name()}` is one opaque token in this grammar,
; so snippet calls are not tagged. Script declarations belong to the injected JavaScript or
; TypeScript, so markup holds no other definitions.

(snippet_statement
  (snippet_start
    (snippet_name) @name)) @definition.function

([
  (start_tag (tag_name) @name)
  (self_closing_tag (tag_name) @name)
] @reference.class
  (#match? @name "^[A-Z]"))
