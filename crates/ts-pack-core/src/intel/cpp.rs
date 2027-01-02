//! Declarations in C++ and the grammars that share its declarators.
//!
//! A function in these grammars has no `name` field. Its name is at the bottom
//! of its `declarator`, under whatever pointers, references and parentheses the
//! return type needs, while the first identifier directly under the node is
//! often the return type: `float4 shade(float3 n)` is `shade`, not `float4`.
//!
//! Types and namespaces are items where they are defined, which the grammar
//! marks with a `body`, and nest what that body declares. A nameless one is
//! transparent. A `template_declaration` belongs to the item it introduces, so
//! its parameters are in the signature and its span.
//!
//! A function declared without a body is an item too, as it is for C: it is what
//! a reader of a header is looking for. Function pointers, forward declarations,
//! friends declared but not defined, and functions declared inside a function
//! body are not. A type defined inside one is, as it is for Java and Python.
//!
//! C itself has its own adapter, [`super::c`].

use tree_sitter::Node;

use super::intelligence::node_text;
use super::types::StructureKind;

/// Whether `language` spells functions and types the way C++ does.
pub(super) fn is_family(language: &str) -> bool {
    matches!(
        language,
        "arduino"
            | "cpp"
            | "cuda"
            | "glsl"
            | "hlsl"
            | "ispc"
            | "metal"
            | "mql5"
            | "objc"
            | "objcpp"
            | "opencl"
            | "slang"
    )
}

/// What a node declares.
pub(super) enum Declaration<'tree> {
    /// One item, which nests what `body` declares.
    Item {
        kind: StructureKind,
        name: String,
        body: Option<Node<'tree>>,
    },
    /// Functions declared without a body, usually one: `int a(), b();` is two.
    Prototypes { kind: StructureKind, names: Vec<String> },
}

/// What surrounds a declaration, which decides what it declares.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Scope {
    /// A file, a namespace or a type.
    Members,
    /// A block of statements, where `std::string text(other);` is a variable
    /// that reads as a function taking an `other`.
    Block,
    Friend,
}

/// The scopes around the node being walked, innermost last.
///
/// Kept on the way down because looking a parent up costs as much as the node
/// is deep.
#[derive(Default)]
pub(super) struct Scopes {
    open: Vec<(usize, Scope)>,
    /// Node id of a block that is the body of a type or namespace which a macro
    /// made the grammar read as a function.
    members_block: Option<usize>,
}

impl Scopes {
    /// Drop the scopes that do not contain a node at `depth`.
    pub(super) fn leave(&mut self, depth: usize) {
        while self.open.last().is_some_and(|(opened, _)| depth <= *opened) {
            self.open.pop();
        }
    }

    fn current(&self) -> Scope {
        self.open.last().map_or(Scope::Members, |(_, scope)| *scope)
    }

    /// Record the scope `node` opens, if it opens one.
    pub(super) fn enter(&mut self, node: &Node<'_>, depth: usize, source: &str) {
        let scope = match node.kind() {
            "field_declaration_list" | "declaration_list" => Scope::Members,
            "compound_statement" if self.members_block == Some(node.id()) => Scope::Members,
            // ~keep Not every block belongs to an item: `TEST_CASE("adds") { }`
            // ~keep and a lambda have one too.
            "compound_statement" => Scope::Block,
            "friend_declaration" => Scope::Friend,
            "function_definition" | "template_declaration" => {
                if let Some(body) = self.misread_body(&templated(*node), source) {
                    self.members_block = Some(body.id());
                }
                return;
            }
            _ => return,
        };
        self.open.push((depth, scope));
    }

    /// The body of a `function_definition` that defines no function.
    fn misread_body<'tree>(&self, node: &Node<'tree>, source: &str) -> Option<Node<'tree>> {
        if node.kind() != "function_definition" {
            return None;
        }
        let is_namespace = || {
            self.current() == Scope::Members
                && node
                    .child_by_field_name("declarator")
                    .is_some_and(|declarator| function_name(declarator, source).is_none())
        };
        (type_behind_macro(node).is_some() || is_namespace())
            .then(|| node.child_by_field_name("body"))
            .flatten()
    }
}

/// The declaration `node` makes, given the kind of the item it sits in and the
/// scopes around it.
pub(super) fn declaration<'tree>(
    node: &Node<'tree>,
    source: &str,
    enclosing: Option<&StructureKind>,
    scopes: &Scopes,
) -> Option<Declaration<'tree>> {
    let scope = scopes.current();
    let declared = templated(*node);
    match declared.kind() {
        "function_definition" => Some(Declaration::Item {
            kind: type_behind_macro(&declared).unwrap_or_else(|| function_kind(scope, enclosing)),
            name: definition_name(&declared, source)?.to_string(),
            body: declared.child_by_field_name("body"),
        }),
        "declaration" | "field_declaration" if scope == Scope::Members => {
            let kind = function_kind(scope, enclosing);
            let mut cursor = declared.walk();
            let mut names = declared
                .children_by_field_name("declarator", &mut cursor)
                .filter_map(|declarator| function_name(declarator, source))
                .map(str::to_string);
            // ~keep An item for the template keeps the walk from reporting the
            // ~keep declaration inside it a second time.
            if node.id() != declared.id() {
                let name = names.next()?;
                return Some(Declaration::Item { kind, name, body: None });
            }
            let names: Vec<String> = names.collect();
            (!names.is_empty()).then_some(Declaration::Prototypes { kind, names })
        }
        "namespace_definition" => defined(&declared, source, StructureKind::Namespace),
        kind => defined(&declared, source, type_kind(kind)?),
    }
}

/// The name a `function_definition` defines.
pub(super) fn definition_name<'source>(node: &Node<'_>, source: &'source str) -> Option<&'source str> {
    let declarator = node.child_by_field_name("declarator")?;
    if type_behind_macro(node).is_none() {
        return function_name(declarator, source);
    }
    // ~keep With a base class, the base takes the declarator's place.
    let mut cursor = node.walk();
    let name = node
        .named_children(&mut cursor)
        .find(|child| child.kind() == "macro_modifier")
        .unwrap_or(declarator);
    Some(node_text(&name, source))
}

/// The kind of type a `function_definition` really defines, if it does.
///
/// `class API Mesh { ... };` parses as a function returning `class API`, because
/// the grammar cannot know that `API` is a macro. No function has a name without
/// parameters, which is what tells the two apart.
fn type_behind_macro(node: &Node<'_>) -> Option<StructureKind> {
    let specifier = node.child_by_field_name("type")?;
    let kind = type_kind(specifier.kind())?;
    let declarator = node.child_by_field_name("declarator")?;
    (specifier.child_by_field_name("body").is_none() && is_name(&declarator)).then_some(kind)
}

fn type_kind(node_kind: &str) -> Option<StructureKind> {
    match node_kind {
        "class_specifier" => Some(StructureKind::Class),
        "struct_specifier" => Some(StructureKind::Struct),
        "union_specifier" => Some(StructureKind::Other("Union".to_string())),
        "enum_specifier" => Some(StructureKind::Enum),
        _ => None,
    }
}

/// The name of the function `declarator` declares, or `None` where it declares
/// a variable: `int (*hook)(int)` is a pointer, although it has parameters.
///
/// Iterative because a declarator is as deep as the source makes it.
fn function_name<'source>(declarator: Node<'_>, source: &'source str) -> Option<&'source str> {
    let mut current = declarator;
    loop {
        match current.kind() {
            "pointer_declarator"
            | "reference_declarator"
            | "array_declarator"
            | "parenthesized_declarator"
            | "attributed_declarator" => {
                current = inner_declarator(&current)?;
            }
            "function_declarator" => {
                let mut inner = current.child_by_field_name("declarator")?;
                while inner.kind() == "parenthesized_declarator" {
                    inner = inner_declarator(&inner)?;
                }
                if is_name(&inner) {
                    return Some(node_text(&inner, source));
                }
                current = inner;
            }
            "operator_cast" | "qualified_identifier" => return conversion_name(&current, source),
            _ => return None,
        }
    }
}

/// `operator bool` or `Mesh::operator int *`, which have no declarator around
/// them: the parameters are inside the operator, at the bottom of a declarator
/// that starts with the `*` or `&` of the type.
fn conversion_name<'source>(node: &Node<'_>, source: &'source str) -> Option<&'source str> {
    let mut operator = *node;
    while operator.kind() == "qualified_identifier" {
        operator = operator.child_by_field_name("name")?;
    }
    if operator.kind() != "operator_cast" {
        return None;
    }
    let mut parameters = operator.child_by_field_name("declarator")?;
    while parameters.kind() != "abstract_function_declarator" {
        parameters = inner_declarator(&parameters)?;
    }
    Some(source.get(node.start_byte()..parameters.start_byte())?.trim_end())
}

/// The declaration a `template_declaration` introduces, or `node` itself.
fn templated(node: Node<'_>) -> Node<'_> {
    let mut current = node;
    while current.kind() == "template_declaration" {
        let mut cursor = current.walk();
        let Some(inner) = current
            .named_children(&mut cursor)
            .filter(|child| !child.is_extra())
            .last()
        else {
            break;
        };
        current = inner;
    }
    current
}

fn defined<'tree>(node: &Node<'tree>, source: &str, kind: StructureKind) -> Option<Declaration<'tree>> {
    let name = node.child_by_field_name("name")?;
    let body = node.child_by_field_name("body")?;
    Some(Declaration::Item {
        kind,
        name: node_text(&name, source).to_string(),
        body: Some(body),
    })
}

/// A function declared directly in a type is its method, unless it is a friend.
fn function_kind(scope: Scope, enclosing: Option<&StructureKind>) -> StructureKind {
    if is_type(enclosing) && scope != Scope::Friend {
        StructureKind::Method
    } else {
        StructureKind::Function
    }
}

fn is_type(kind: Option<&StructureKind>) -> bool {
    match kind {
        Some(StructureKind::Class | StructureKind::Struct) => true,
        Some(StructureKind::Other(label)) => label == "Union",
        _ => false,
    }
}

/// The declarator `node` wraps, which a reference and parentheses hold as an
/// unnamed child rather than in the `declarator` field.
fn inner_declarator<'tree>(node: &Node<'tree>) -> Option<Node<'tree>> {
    node.child_by_field_name("declarator").or_else(|| {
        let mut cursor = node.walk();
        node.named_children(&mut cursor)
            .find(|child| child.kind().ends_with("declarator") || is_name(child))
    })
}

fn is_name(node: &Node<'_>) -> bool {
    matches!(
        node.kind(),
        "identifier"
            | "field_identifier"
            | "type_identifier"
            | "qualified_identifier"
            | "template_function"
            | "destructor_name"
            | "operator_name"
    )
}
