# 変えたこと

版ごとに、画面と、読む先（glossary-server）の要る版と、動かし方（設定・image）が変わったかを書く。release の workflow は、tag の版の節（`## <版>`）が無いと何も出さない（`ci/check-release-version.sh`）。出す時に、下の「未公開」の節を `## <版>` にする。

## 未公開

- 骨を置く（GLOSSARY-3）。画面を配る server（`/healthz`・代わりの画面の file・アクセス制御）と、CI・image・docs。
  - 画面は、作っている途中と書いた代わりの 1 枚（`/`）。一覧・用語の頁・絵（星図・地図・流れ）は、これから足す。
  - まだ glossary-server を読まない（読む所は、次の段で足す）。
  - 動かし方: image `ghcr.io/uraitakahito/glossary-view`・container の名 `glossary-view`・口 `127.0.0.1:8826`。設定は `GLOSSARY_VIEW_LISTEN` だけ。
