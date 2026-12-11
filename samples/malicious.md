# Hostile document

Everything below must render as inert text or be stripped by the sanitizer.
No dialogs, no navigation, no network requests, no layout takeover.

<script>alert(1)</script>

<img src=x onerror="alert(2)">

<a href="javascript:alert(3)">js link</a>

<iframe src="https://evil.example"></iframe>

<svg onload="alert(4)"><script>alert(5)</script></svg>

<object data="data:text/html;base64,PHNjcmlwdD5hbGVydCg2KTwvc2NyaXB0Pg=="></object>

<embed src="https://evil.example/plugin.swf">

<form action="https://evil.example"><input name="x"><button>send</button></form>

<meta http-equiv="refresh" content="0;url=https://evil.example">

<details ontoggle="alert(7)">toggle me</details>

<table background="javascript:alert(8)"><tr><td>bg attr</td></tr></table>

<div style="position:fixed;inset:0;background:red">style attr</div>

<a href="data:text/html;base64,PHNjcmlwdD5hbGVydCgxKTwvc2NyaXB0Pg==">data href</a>

<marquee onstart="alert(10)">marquee</marquee>

<input type="text" onfocus="alert(11)" autofocus>

<style>body{display:none}</style>

[traversal link](../../../secret.md)

![outside image](../../../secret.png)

<a href="#valid-anchor">this one is fine</a>

Base tag hijack: <base href="https://evil.example/">

XSS via handler after quoted attr: <img src=x alt="quote" onerror="alert(12)">
