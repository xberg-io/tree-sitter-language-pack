; ~keep Self-contained: the pack does not resolve `; inherits:`. Concatenated from:
; ~keep   github.com/grammar-grove/tree-sitter-typescript (MIT)
; ~keep   github.com/ember-tooling/tree-sitter-glimmer-typescript (MIT)

; ~keep ---- TypeScript (a copy of the JavaScript query) ----

; Copied from https://github.com/grammar-grove/tree-sitter-javascript (queries/injections.scm)
; at 28351cd36048b3d21fdd3312e2b807a08e4ee840. MIT license, see ../../LICENSE.

; Parse the contents of tagged template literals using
; a language inferred from the tag.

(call_expression
  function: [
    (identifier) @injection.language
    (member_expression
      property: (property_identifier) @injection.language)
  ]
  arguments: (template_string (string_fragment) @injection.content)
  (#set! injection.combined)
  (#set! injection.include-children))


; Parse regex syntax within regex literals

((regex_pattern) @injection.content
 (#set! injection.language "regex"))

 ; Parse JSDoc annotations in comments

((comment) @injection.content
 (#set! injection.language "jsdoc"))

; Parse Ember/Glimmer/Handlebars/HTMLBars/etc. template literals
; e.g.: await render(hbs`<SomeComponent />`)
(call_expression
  function: ((identifier) @_name
             (#eq? @_name "hbs"))
  arguments: ((template_string) @glimmer
              (#offset! @glimmer 0 1 0 -1)))

; ~keep ---- Glimmer TypeScript (its `hbs` pattern is already above) ----

; Ember Unified <template> syntax
; e.g.: <template><SomeComponent @arg={{double @value}} /></template>
((glimmer_template) @injection.content
  (#set! injection.language "glimmer")
  (#set! injection.include-children))
