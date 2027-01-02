//! Structure and chunk names for C++ and the grammars that share its declarators.
//!
//! These grammars have no `name` field on a function: the name is at the bottom
//! of its `declarator`, and the first identifier under the node is often the
//! return type.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use tree_sitter_language_pack::{Pack, ProcessConfig, ProcessResult, StructureItem, StructureKind};

fn extract(source: &str, language: &str) -> ProcessResult {
    let result = extract_with_recovery(source, language);
    assert_eq!(result.metrics.error_count, 0, "fixture must parse without recovery");
    result
}

/// For source the grammar cannot parse cleanly, because a macro hides its shape.
fn extract_with_recovery(source: &str, language: &str) -> ProcessResult {
    Pack::new()
        .process(source, &ProcessConfig::new(language).all())
        .expect("real grammar required; build with TSLP_LANGUAGES=cpp,glsl,hlsl")
}

/// One line per item, indented by nesting: `Kind name`.
fn outline(items: &[StructureItem]) -> Vec<String> {
    fn push(items: &[StructureItem], depth: usize, lines: &mut Vec<String>) {
        for item in items {
            let kind = match &item.kind {
                StructureKind::Other(label) => label.clone(),
                kind => format!("{kind:?}"),
            };
            let name = item.name.as_deref().unwrap_or("<unnamed>");
            lines.push(format!("{}{kind} {name}", "  ".repeat(depth)));
            push(&item.children, depth + 1, lines);
        }
    }
    let mut lines = Vec::new();
    push(items, 0, &mut lines);
    lines
}

#[test]
fn cpp_functions_are_named_by_their_declarator_not_their_return_type() {
    let source = "int plain(int n) { return n; }
Mesh build(int n) { return Mesh(n); }
std::vector<int> list(int n) { return std::vector<int>(n); }
int *pointer() { return nullptr; }
const Mesh &reference(const Mesh &m) { return m; }
auto trailing() -> Mesh { return Mesh(); }
int (parenthesized)(int n) { return n; }
int (*returns_function_pointer(void))(int) { return nullptr; }
int (*returns_array_pointer())[4] { return nullptr; }
int (&returns_array_reference())[4] { return table; }
template <typename T> T largest(T a, T b) { return a > b ? a : b; }
template <> int largest<int>(int a, int b) { return a; }
bool operator==(const Mesh &a, const Mesh &b) { return true; }
";
    assert_eq!(
        outline(&extract(source, "cpp").structure),
        [
            "Function plain",
            "Function build",
            "Function list",
            "Function pointer",
            "Function reference",
            "Function trailing",
            "Function parenthesized",
            "Function returns_function_pointer",
            "Function returns_array_pointer",
            "Function returns_array_reference",
            "Function largest",
            "Function largest<int>",
            "Function operator==",
        ]
    );
}

#[test]
fn cpp_members_defined_outside_their_class_keep_their_qualified_name() {
    let source = "Mesh::Mesh(int n) : count(n) {}
Mesh::~Mesh() {}
float Mesh::area() const { return 1.0f; }
int *geo::Mesh::data() { return nullptr; }
Mesh &Mesh::operator=(const Mesh &other) { return *this; }
Mesh::operator bool() const { return true; }
";
    assert_eq!(
        outline(&extract(source, "cpp").structure),
        [
            "Function Mesh::Mesh",
            "Function Mesh::~Mesh",
            "Function Mesh::area",
            "Function geo::Mesh::data",
            "Function Mesh::operator=",
            "Function Mesh::operator bool",
        ]
    );
}

#[test]
fn cpp_conversion_operators_are_named_by_the_whole_type_they_convert_to() {
    let source = "struct Handle {
  operator int() const;
  operator int*() const;
  operator const Mesh &() const { return mesh; }
  operator Mesh &&();
  operator char **();
};
Handle::operator int*() const { return nullptr; }
";
    assert_eq!(
        outline(&extract(source, "cpp").structure),
        [
            "Struct Handle",
            "  Method operator int",
            "  Method operator int*",
            "  Method operator const Mesh &",
            "  Method operator Mesh &&",
            "  Method operator char **",
            "Function Handle::operator int*",
        ]
    );
}

#[test]
fn cpp_namespaces_and_types_nest_what_they_declare() {
    let source = "namespace geo::detail {
class Mesh : public Shape {
public:
  Mesh();
  ~Mesh();
  explicit operator bool() const { return true; }
  float area() const;
  int *data() { return nullptr; }
  template <typename T> T as() const;
  Mesh(const Mesh &) = delete;
  friend bool operator==(const Mesh &a, const Mesh &b) { return true; }
  struct Edge { int from; int to; };
  enum class Mode : int { Solid, Wire };
private:
  int count;
};
template <typename T> struct Hash<T *> { int operator()(T *t) const; };
union Word { int i; float f; };
int helper(int n);
}
namespace {
int hidden() { return 0; }
}
extern \"C\" {
int exported(void);
}
";
    assert_eq!(
        outline(&extract(source, "cpp").structure),
        [
            "Namespace geo::detail",
            "  Class Mesh",
            "    Method Mesh",
            "    Method ~Mesh",
            "    Method operator bool",
            "    Method area",
            "    Method data",
            "    Method as",
            "    Method Mesh",
            "    Function operator==",
            "    Struct Edge",
            "    Enum Mode",
            "  Struct Hash<T *>",
            "    Method operator()",
            "  Union Word",
            "  Function helper",
            "Function hidden",
            "Function exported",
        ]
    );
}

// The grammar cannot know that a macro is not the name, so it reads each of
// these as a function that returns a `class API` and is named after the class, or
// after its base.
#[test]
fn cpp_types_behind_an_export_macro_keep_their_own_name_and_kind() {
    let source = "class API Mesh {
  float area() const;
};
struct API Options { int count; };
namespace geo { class API Shape { void draw(); }; }
template <typename T> class API Box { T value(); };
";
    assert_eq!(
        outline(&extract(source, "cpp").structure),
        [
            "Class Mesh",
            "  Method area",
            "Struct Options",
            "Namespace geo",
            "  Class Shape",
            "    Method draw",
            "Class Box",
            "  Method value",
        ]
    );

    let derived = "class API Cube : public Mesh { void draw(); };
class API Sphere : public geo::Shape { void draw(); };
class API Node : public std::enable_shared_from_this<Node> { void draw(); };
";
    let types: Vec<String> = outline(&extract_with_recovery(derived, "cpp").structure)
        .into_iter()
        .filter(|line| !line.starts_with(' '))
        .collect();
    assert_eq!(types, ["Class Cube", "Class Sphere", "Class Node"]);
}

#[test]
fn cpp_names_that_define_nothing_are_not_items() {
    let source = "class Forward;
struct Opaque *handle;
enum class Later : int;
int (*callback)(int);
int (*callbacks[4])(int);
int table[4];
int (*row)[4];
int Mesh::count = 0;
template class Hash<int>;
struct { int x; } nameless;
class Holder {
  friend class Forward;
  friend void swap(Holder &a, Holder &b);
  int (*hook)(int);
  int count = [] { int local(int); return 0; }();
  Forward *next;
};
void run() {
  std::string text(other);
  int nested(int);
#ifdef DEBUG
  std::string label(text);
#endif
}
";
    assert_eq!(
        outline(&extract(source, "cpp").structure),
        ["Class Holder", "Function run"]
    );
}

#[test]
fn cpp_blocks_behind_a_macro_are_not_functions_and_their_locals_are_not_either() {
    let source = "TEST_CASE(\"adds\") {
  std::lock_guard<std::mutex> lock(mutex);
#ifdef DEBUG
  std::string label(text);
#endif
}
TEST_SUITE(\"mesh\") {
namespace fixtures {
int prepare(int);
}
}
BEGIN_NAMESPACE
namespace detail {
int helper() { return 1; }
int declared(int);
template <typename T> void write(T value);
}
";
    assert_eq!(
        outline(&extract_with_recovery(source, "cpp").structure),
        [
            "Namespace fixtures",
            "  Function prepare",
            "Function helper",
            "Function declared",
            "Function write",
        ]
    );
}

#[test]
fn cpp_types_defined_in_a_function_are_items_but_functions_declared_there_are_not() {
    let source = "void run() {
  struct Local { void member(); };
  class API Exported { void member(); };
  int nested(int);
  FOREACH item {
    std::string text(other);
  }
}
TEST_CASE(\"adds\") {
  struct Fixture { void member(); };
  int nested(int);
}
";
    assert_eq!(
        outline(&extract_with_recovery(source, "cpp").structure),
        [
            "Function run",
            "  Struct Local",
            "    Method member",
            "  Class Exported",
            "    Method member",
            "Struct Fixture",
            "  Method member",
        ]
    );
}

#[test]
fn cpp_members_of_a_type_behind_an_export_macro_survive_conditional_compilation() {
    let source = "class API Mesh {
#ifdef DEBUG
  void check() const;
#endif
  int count() { int local(int); return 0; }
};
";
    assert_eq!(
        outline(&extract(source, "cpp").structure),
        ["Class Mesh", "  Method check", "  Method count"]
    );
}

#[test]
fn cpp_every_function_in_one_declaration_is_an_item() {
    let source = "int first(int), second(int), value;\n";
    assert_eq!(
        outline(&extract(source, "cpp").structure),
        ["Function first", "Function second"]
    );
}

#[test]
fn cpp_templates_keep_their_parameters_documentation_and_span() {
    let source = "/// Returns the larger value.
template <typename T>
T largest(T a, T b) {
  return a > b ? a : b;
}
";
    let result = extract(source, "cpp");
    let item = &result.structure[0];
    assert_eq!(item.name.as_deref(), Some("largest"));
    assert_eq!(
        item.signature.as_deref(),
        Some("template <typename T>\nT largest(T a, T b)")
    );
    assert_eq!(item.doc_comment.as_deref(), Some("/// Returns the larger value."));
    assert_eq!((item.span.start_line, item.span.end_line), (1, 4));
    assert_eq!(item.body_span.as_ref().map(|body| body.start_line), Some(2));
}

#[test]
fn shader_functions_are_not_named_after_their_vector_return_type() {
    let hlsl = "struct VSOut { float4 pos : SV_Position; };
float4 Lighting(float3 n) { return float4(n, 1); }
float4 PSMain(VSOut i) : SV_Target { return Lighting(i.pos.xyz); }
[numthreads(8, 8, 1)]
void CSMain(uint3 id : SV_DispatchThreadID) { }
";
    assert_eq!(
        outline(&extract(hlsl, "hlsl").structure),
        [
            "Struct VSOut",
            "Function Lighting",
            "Function PSMain",
            "Function CSMain",
        ]
    );

    let glsl = "#version 450
struct Light { vec3 position; };
vec3 shade(vec3 n);
vec3 shade(vec3 n) { return n; }
void main() { }
";
    assert_eq!(
        outline(&extract(glsl, "glsl").structure),
        ["Struct Light", "Function shade", "Function shade", "Function main"]
    );
}

#[test]
fn cpp_chunks_report_declared_names() {
    let source = "class Mesh {
  float area() const;
};
float Mesh::area() const { return 1.0f; }
std::vector<int> list(int n) { return std::vector<int>(n); }
class API Cube : public Mesh { void draw(); };
";
    let names = |max_size: usize| -> Vec<String> {
        let config = ProcessConfig::new("cpp").with_chunking(max_size);
        let result = Pack::new().process(source, &config).expect("cpp grammar");
        result
            .chunks
            .iter()
            .flat_map(|chunk| chunk.metadata.symbols_defined.clone())
            .collect()
    };
    assert_eq!(names(4096), ["Mesh", "Mesh::area", "list", "Cube"]);
    assert_eq!(names(64), ["Mesh", "Mesh::area", "list", "Cube"]);
}
