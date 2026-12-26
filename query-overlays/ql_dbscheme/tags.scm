(table
  tableName: (tableName
    (simpleId) @name)) @definition.class

(column
  colName: (simpleId) @name) @definition.field

; A unique column that is not a reference introduces the database type of its key.
(column
  isUnique: (unique)
  colType: (colType
    (dbtype) @name)
  !isRef) @definition.type

(column
  colType: (colType
    (dbtype) @name)
  isRef: (ref)) @reference.type

(unionDecl
  base: (dbtype) @name) @definition.type

(unionDecl
  ["=" "|"]
  .
  (dbtype) @name) @reference.type

(caseDecl
  base: (dbtype) @name) @reference.type

(branch
  (dbtype) @name) @definition.type
