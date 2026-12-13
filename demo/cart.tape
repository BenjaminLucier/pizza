# The README's cart screenshot, once in a dark and once in a light terminal: a large pizza with
# pepperoni added from the menu, priced. record.sh fills in the @...@ placeholders and runs this
# against the stand-in Domino's, so nothing is ordered.

Output "@TMP@/cart-@SET@.gif"
Set Shell "bash"
Set FontSize 20
Set Width 1400
Set Height 720
Set Padding 30
# The terminal's colour scheme, which pizza draws in.
Set Theme "@SCHEME@"

Hide
Type "PS1='$ '; clear"
Enter
Show

Type "pizza order --store 7764"
Enter
Sleep 2s
Type "large hand"
Sleep 0.5s
Enter
Sleep 0.5s
Enter
Sleep 0.5s
Type "pepp"
Sleep 0.3s
Space
Sleep 0.3s
Enter
Sleep 0.5s
Enter
Sleep 2s
Screenshot "@OUT@/@SET@/cart.png"
Sleep 0.5s
# Leave without ordering.
Ctrl+C
Sleep 0.5s
