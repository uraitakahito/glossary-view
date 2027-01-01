# glossary-view

用語集（glossary）の画面。正本を持つ glossary-server を読み、用語の一覧・用語 1 つの頁と、用語どうしの関わりの図（WebGL）を見せる。読むだけで、直す・承認する操作は持たない。API の client は glossary-server の Smithy の定めから作る。作りかけです。

A viewer for glossaries. It reads glossary-server, which holds the source of truth, and shows the term list, a page for each term, and pictures of how terms relate (WebGL). It is read-only and has no editing or approval actions. The API client is generated from glossary-server's Smithy definitions. Work in progress.
