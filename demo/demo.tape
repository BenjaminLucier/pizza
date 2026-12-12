# The README's animated demo: find a store, look up a pizza, price it. record.sh fills in the @...@
# placeholders and runs this against the stand-in Domino's, so nothing is ordered.

Output "@OUT@/demo.gif"
Set Shell "bash"
Set FontSize 20
Set Width 1400
Set Height 600
Set Padding 30
# The terminal's colour scheme, which pizza draws in.
Set Theme "@SCHEME@"
Set TypingSpeed 60ms

Hide
Type "PS1='$ '; clear"
Enter
Show

Sleep 0.8s
Type "pizza stores"
Sleep 0.5s
Enter
Sleep 3s

Hide
Type "clear"
Enter
Show
Type "pizza menu --store 7764 large pepperoni"
Sleep 0.5s
Enter
Sleep 3s

Hide
Type "clear"
Enter
Show
Type "pizza order --store 7764 --item '14SCREEN,P=extra'"
Sleep 0.5s
Enter
Sleep 4s
