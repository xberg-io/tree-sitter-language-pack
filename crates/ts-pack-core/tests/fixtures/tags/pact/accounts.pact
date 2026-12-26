(interface account-interface
  (defun balance:decimal (id:string)))

(module accounts GOVERNANCE
  (implements account-interface)

  (defcap GOVERNANCE () true)
  (defschema account balance:decimal owner:object{user})
  (defconst LIMIT 10.0)

  (defpact transfer (amount:decimal)
    (step (debit "a" amount)))

  (defun debit:string (id:string amount:decimal)
    (read coin.ledger id)))
