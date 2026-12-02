Dim counter As Integer = 0

Sub Greet(name As String)
  Print name
  counter = counter + 1
End Sub

Function Add(a As Integer, b As Integer) As Integer
  Dim total As Integer = a + b
  Greet("Add")
  Return total
End Function

Function Describe(value As Integer) As String
  Return Str(value)
End Function

Greet("world")
Print Add(2, 3)
Print Describe(Add(1, 2))
