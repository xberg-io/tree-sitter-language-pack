; StrictDoc: the document title and every section title are headings (`definition.section`).
; Requirement and grammar declarations are names the grammar exposes: a requirement's UID names
; the node and a grammar element's TAG names the type it defines. Parent/child relations point at
; those UIDs.
;
; The vendored query used roles outside the tag vocabulary (definition.document.*,
; definition.grammar.*, definition.node.*), so this overlay replaces it. Field labels such as
; `STATEMENT` or `TITLE` are fixed schema keywords, not names.

(source_file
  title: (single_line_string) @name) @definition.section

(section_body
  title: (single_line_string) @name) @definition.section

; `UID: REQ-001` in a requirement, simple or composite (the composite node holds the same
; `sdoc_node_field_uid` shape).
(sdoc_node_field_uid
  uid: (uid_string) @name) @definition.label

; `- TAG: REQUIREMENT` in the grammar block defines that requirement type.
(grammar_element
  requirement_type: (requirement_type) @name) @definition.type

; `- TYPE: Parent` / `- TYPE: Child` with `VALUE: REQ-001` points at a requirement UID.
; An `[ANCHOR: name]` and an inline `[LINK: name]` carry their name in an anonymous pattern
; token, so neither has a child node a clean name can be read from; they are not tagged.
(parent_req_reference
  ref_uid: (req_reference_value_id) @name) @reference.label

(child_req_reference
  ref_uid: (req_reference_value_id) @name) @reference.label
