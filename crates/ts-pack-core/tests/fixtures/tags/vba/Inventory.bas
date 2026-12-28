Attribute VB_Name = "Inventory"
Option Explicit

Private Declare PtrSafe Sub Sleep Lib "kernel32" (ByVal ms As Long)
Private Declare PtrSafe Function GetTick Lib "kernel32" Alias "GetTickCount" () As Long

Private Const MaxItems As Long = 10
Private itemCount As Long

Public Event Changed(ByVal total As Long)

Public Type Item
    Title As String
End Type

Public Enum Status
    Active = 1
    Retired = 2
End Enum

Public Sub AddItem()
    Dim previous As Long
    previous = itemCount
10 itemCount = previous + 1
Again:
20:
    If itemCount < MaxItems Then GoTo Again
    RaiseEvent Changed(itemCount)
End Sub

Public Function Total() As Long
    Total = itemCount
End Function

Public Property Get Count() As Long
    Count = itemCount
End Property

Public Property Let Capacity(ByVal value As Long)
    itemCount = value
End Property

Public Property Set Owner(ByVal value As Object)
End Property

#If VBA7 Then
Public Sub OpenWide()
#Else
Public Sub OpenNarrow()
#End If
    Beep
End Sub

#If VBA7 Then
Public Function ReadWide() As LongPtr
#Else
Public Function ReadNarrow() As Long
#End If
    Beep
End Function

#If VBA7 Then
Public Property Get HandleWide() As LongPtr
#Else
Public Property Get HandleNarrow() As Long
#End If
    Beep
End Property
