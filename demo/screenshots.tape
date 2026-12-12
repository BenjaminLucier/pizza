# The README's screenshots, once in a dark and once in a light terminal. record.sh fills in the @...@
# placeholders and runs this against the stand-in Domino's, so nothing is ordered.

Output "@TMP@/screenshots-@SET@.gif"
Set Shell "bash"
Set FontSize 20
Set Width 1400
Set Height 400
Set Padding 30
# The terminal's colour scheme, which pizza draws in.
Set Theme "@SCHEME@"

Hide
Type "PS1='$ '; clear"
Enter
Show

Type "pizza stores"
Enter
Sleep 2s
Screenshot "@OUT@/@SET@/stores.png"
Sleep 0.5s

Hide
Type "clear"
Enter
Show
Type "pizza menu --store 7764 large pepperoni"
Enter
Sleep 2s
Screenshot "@OUT@/@SET@/menu.png"
Sleep 0.5s

Hide
Type "clear"
Enter
Show
Type "pizza order --store 7764 --item '14SCREEN,P=extra'"
Enter
Sleep 2s
Screenshot "@OUT@/@SET@/order.png"
Sleep 0.5s
