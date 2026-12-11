# Broken and malformed

Malformed input must degrade gracefully: no panic, no blank window, readable
output for whatever is salvageable.

Unclosed fence swallows the rest of the document:

```text
this fence never closes

Table with a column count mismatch:

| a | b |
|---|
| 1 | 2 | 3 |

Unclosed link and image syntax:

[unclosed link](
![unclosed image](

Footnote reference with no definition:

See note[^missing].

Empty heading and empty list markers:

####

-

1.

Math that never closes:

$$ \int_0^1

Broken inline HTML:

<div><span>unclosed spans everywhere

Stray emphasis and backticks:

**bold never closed `code never closed

Control characters in text:

A B C

Very long unbroken word: aaaaaaaaaa bbbbbbbbbb cccccccccc dddddddddd eeeeeeeeee ffffffffff gggggggggg hhhhhhhhhh iiiiiiiiii jjjjjjjjjj kkkkkkkkkk llllllllll mmmmmmmmmm

Empty document body follows after a blank line:

