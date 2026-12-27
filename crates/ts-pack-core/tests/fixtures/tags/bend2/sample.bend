type Option<A: Type> is Type:
  None{}
  Some{value: A}

law same_nat: Nat -> Nat

def identity(x: Nat) -> Nat: x

def apply_identity(x: Option<Nat>) -> Nat: identity(x)
