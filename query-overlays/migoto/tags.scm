; Names are the header identifier without the section prefix, which is the
; form callable and resource references use.

(setting_section
  header: (setting_section_header
    (header_prefix) @_prefix
    (header_identifier) @name)
  (#match? @_prefix "(?i)^(resource|pool)")) @definition.class

(setting_section
  header: (setting_section_header
    (header_identifier) @name)) @definition.section

(commandlist_section
  header: (commandlist_section_header
    (header_prefix) @_prefix
    (header_identifier) @name)
  (#match? @_prefix "(?i)(commandlist|customshader)")) @definition.function

(commandlist_section
  header: (commandlist_section_header
    (header_identifier) @name)) @definition.section

(constants_section
  header: (constants_section_header
    (header_identifier) @name)) @definition.section

(key_section
  header: (key_section_header
    (header_identifier) @name)) @definition.section

(preset_section
  header: (preset_section_header
    (header_identifier) @name)) @definition.section

(shader_regex_pattern_section
  header: (shader_regex_pattern_header
    (header_identifier) @name)) @definition.section

(shader_regex_replace_section
  header: (shader_regex_replace_header
    (header_identifier) @name)) @definition.section

(shader_regex_declarations_section
  header: (shader_regex_declarations_header
    (header_identifier) @name)) @definition.section

(shader_regex_commandlist_section
  header: (shader_regex_commandlist_header
    (header_identifier) @name)) @definition.section

(callable_commandlist
  (section_identifier) @name) @reference.call

(callable_customshader
  (section_identifier) @name) @reference.call

(custom_resource
  (section_identifier) @name) @reference.class

(resource_pool
  (section_identifier) @name) @reference.class

(resource_filter
  (section_identifier) @name) @reference.class
