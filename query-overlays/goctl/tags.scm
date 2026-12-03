; goctl API DSL. A `service` declares an API group, a `type` declares a request or response
; struct (or a type alias), each struct field is a field, and `@handler` names a generated handler
; function. Route request and response bodies and field types name declared types. Import paths
; are quoted `VALUE` tokens with no child holding the bare path, so they are not tagged.

(serviceSpec
  (serviceName (IDENT) @name)) @definition.interface

(structType
  (structNameId (IDENT) @name)) @definition.class

(typeAlias
  (structNameId (IDENT) @name)) @definition.type

(typeGroupAlias
  (structNameId (IDENT) @name)) @definition.type

(normalField
  (fieldName (IDENT) @name)) @definition.field

(serviceHandlerNew
  (handlerValue (IDENT) @name)) @definition.function

; `get /user/info/:id (UserInfoReq) returns (UserInfoResp)` names request and response types.
(body
  (IDENT) @name) @reference.type

; `Owner UserInfoReq` names the last segment of a qualified type.
(normalFieldType
  (referenceId
    (IDENT) @name .)) @reference.type
