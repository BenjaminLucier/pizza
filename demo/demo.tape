# The README's animated demo: find a store, look up a pizza, build an order in the cart and price
# it. record.sh fills in the @...@
# placeholders and runs this against the stand-in Domino's, so nothing is ordered.

Output "@OUT@/demo.gif"
Set Shell "bash"
Set FontSize 20
Set Width 1400
Set Height 860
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
Type "pizza order --store 7764"
Sleep 0.5s
Enter
Sleep 2s
Type "large hand"
Sleep 1s
Enter
Sleep 1s
Enter
Sleep 1s
Type "pepp"
Sleep 0.8s
Space
Sleep 0.8s
Enter
Sleep 1s
Enter
Sleep 3s
Enter
Sleep 2s
Down
Sleep 0.4s
Down
Sleep 0.4s
Enter
Sleep 4s
