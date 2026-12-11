# Unicode stress test

CJK: 中文文档测试 — 标题、表格、代码块。
Japanese: 日本語のテスト — 見出しと表と脚注[^j-note]。
Korean: 한국어 테스트 — 제목과 표.
Hebrew: שלום עולם — Arabic: مرحبا بالعالم — Russian: Привет, мир.

Combining marks: café (e + combining acute), ZWJ family 👨‍👩‍👧‍👦,
flags 🇯🇵, shortcode :smile:, zero-width test​ZWSP​inside.

Astral plane: 𝕏 (U+1D54F) and 𐐨 (U+10428).

Long unbroken CJK run without spaces:
中文字符无空格持续很长很长很长很长很长很长很长很长很长

Table with CJK headers and values:

| 名称 | 数量 | ערך |
|---|---:|---|
| 测试 | 42 | 17 |

Code block with mixed scripts:

```python
print("中文 — עברית — 🎉")
```

Footnote with unicode:

[^j-note]: 日本語の脚注です。
