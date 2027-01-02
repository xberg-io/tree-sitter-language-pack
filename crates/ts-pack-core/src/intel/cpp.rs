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
//! friends declared but not defined, and anything declared inside a function
//! body are not.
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

/// The declaration `node` makes, given the kind of the item it sits in.
pub(super) fn declaration<'tree>(
    node: &Node<'tree>,
    source: &str,
    enclosing: Option<&StructureKind>,
) -> Option<Declaration<'tree>> {
    let declared = templated(*node);
    match declared.kind() {
        "function_definition" => Some(Declaration::Item {
            kind: type_behind_macro(&declared).unwrap_or_else(|| function_kind(&declared, enclosing)),
            name: definition_name(&declared, source)?.to_string(),
            body: declared.child_by_field_name("body"),
        }),
        "declaration" | "field_declaration" => {
            if is_local_or_friend(&declared, enclosing) {
                return None;
            }
            let mut cursor = declared.walk();
            let mut names: Vec<String> = declared
                .children_by_field_name("declarator", &mut cursor)
                .filter_map(|declarator| function_name(declarator, source))
                .map(str::to_string)
                .collect();
            let kind = function_kind(&declared, enclosing);
            // ~keep An item for the template keeps the walk from reporting the
            // ~keep declaration inside it a second time.
            if node.id() != declared.id() {
                let name = names.pop()?;
                return Some(Declaration::Item { kind, name, body: None });
            }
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
            "pointer_declarator" | "reference_declarator" | "parenthesized_declarator" | "attributed_declarator" => {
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

/// `operator bool` or `Mesh::operator bool`, which have no declarator around
/// them: their parameters are inside the operator itself.
fn conversion_name<'source>(node: &Node<'_>, source: &'source str) -> Option<&'source str> {
    let mut operator = *node;
    while operator.kind() == "qualified_identifier" {
        operator = operator.child_by_field_name("name")?;
    }
    if operator.kind() != "operator_cast" {
        return None;
    }
    let parameters = operator.child_by_field_name("declarator")?;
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
fn function_kind(node: &Node<'_>, enclosing: Option<&StructureKind>) -> StructureKind {
    if is_type(enclosing) && !has_parent(node, "friend_declaration") {
        StructureKind::Method
    } else {
        StructureKind::Function
    }
}

/// Whether a declaration without a body declares nothing of the file's own.
///
/// In a block, `std::string text(other);` reads as a function that takes an
/// `other`. A block need not belong to a function item: `TEST_CASE("adds") { }`
/// has one too. The body of a type behind a macro is the only block that holds
/// real declarations.
fn is_local_or_friend(node: &Node<'_>, enclosing: Option<&StructureKind>) -> bool {
    matches!(enclosing, Some(StructureKind::Function | StructureKind::Method))
        || has_parent(node, "friend_declaration")
        || (!is_type(enclosing) && has_parent(node, "compound_statement"))
}

fn is_type(kind: Option<&StructureKind>) -> bool {
    match kind {
        Some(StructureKind::Class | StructureKind::Struct) => true,
        Some(StructureKind::Other(label)) => label == "Union",
        _ => false,
    }
}

fn has_parent(node: &Node<'_>, kind: &str) -> bool {
    node.parent().is_some_and(|parent| parent.kind() == kind)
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
