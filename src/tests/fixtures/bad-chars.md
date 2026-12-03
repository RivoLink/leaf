# Problematic Markdown Character Sequences

These sequences triggered bugs in earlier parser versions.

## pulldown-cmark 0.12.x Panic

Pattern: `> : <URL>` after a blank line

```
> A couple of prompting techniques.
> : https://example.test/reel/abc123
```

Causes: `firstpass.rs:1540 unwrap on None` — the parser panics instead of handling the colon-prefixed link reference inside a blockquote.

> A couple of prompting techniques.
> : https://example.test/reel/abc123

## Edge Cases Handled Gracefully

- Bold link in blockquote: `> text [**lien bold**](https://rivolink.mg)`
- Empty link label: `[](https://a.example)`
- Mixed inline styles in links: `[**bold** and `code` and ==mark== and $\alpha$](https://example.test/mixed)`
- Math block adjacent to links: `[a](https://a.test) then $$x^2$$ and [b](https://b.test) after.`
