10 REM Sum the numbers from 1 to 10
20 LET total = 0
30 DIM values(10)
40 FOR i = 1 TO 10
50 LET total = total + i
60 NEXT i
70 PRINT "Sum:"; total
80 GOSUB 200
90 GOTO 300
200 PRINT "Subroutine"
210 RETURN
300 PRINT "done"
310 END
