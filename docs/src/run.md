# 動かす

Apple Container（`container` CLI）で、release の image を動かします。host（glossary-view を動かす環境）の `127.0.0.1` だけに出し、LAN にもインターネットにも開きません。

| 物 | 値 |
|---|---|
| image | `ghcr.io/uraitakahito/glossary-view:latest`（いちばん新しいバージョン。バージョンごとの名 `ghcr.io/uraitakahito/glossary-view:v<version>` も在り、release に digest があります。arm64） |
| container | `glossary-view`（`127.0.0.1:8826` → 中の 8826。メモリは Apple Container の下限の 200 MiB、CPU は 1） |
| URL | host のブラウザから `http://127.0.0.1:8826/`（画面） |
| 読む先 | glossary-server の API（読むだけ。container からは `http://glossary-server.box:8080`） |
| data | 無い（DB も volume も持たない。鍵も token も持たない。glossary-server から読んだ用語集と用語を memory に控えるだけで、止めれば消える） |
| 記録 | `container logs glossary-view`（起きた時の行・止める合図・断った要求の行・glossary-server に聞けなかった時の行） |

## 設定

設定は環境変数 2 つです。起きる時に 1 度読みます。形が違う・待ち受けられないなら、訳を出して起きません。空の値は、書かないのと同じです。

| 名 | 中身 | 既定 |
|---|---|---|
| `GLOSSARY_VIEW_LISTEN` | 待ち受ける所。port を `0` にすると、空いた port を OS が選び、起きた時の記録の行に出る | `127.0.0.1:8826`（image の中では `0.0.0.0:8826`。image の既定のままでよい） |

| `GLOSSARY_VIEW_UPSTREAM_URL` | glossary-server の API の聞く先。`http://<host>:<port>` の形（host は英数字と `.`・`-`、port は 1〜65535。後ろの `/` 1 つは受ける。パス・`https://`・利用者の名は受けない）。形が違えば、名と字を添えた訳を出して起きない。server だけが読む先で、読むだけ（`Host: 127.0.0.1` で送る。token は送らない） | `http://127.0.0.1:8815`（container の外で動かす時だけ届く） |

- container の中の `127.0.0.1` は container 自身で、host の port には届きません。container で動かす時は、呼ぶ先の container の名で `GLOSSARY_VIEW_UPSTREAM_URL=http://glossary-server.box:8080` と書きます（名で届く時。既定の network では、Apple Container の DNS が domain `box` の名を答えます。domain の付かない名では届きません）。
- glossary-server が止まっていても、glossary-view は起きます（起きる時には聞きません）。頁を開いた時に読めなければ、頁に読めない訳が出ます（前に読んだ控えが在る間は、その中身と訳。[画面](screen.md) の「読めない時」）。

## 起こす

初めて作る時の 2 行です。もう `glossary-view` の container が在る時は打ちません（名と口がぶつかって止まります）。止まっているだけなら下の「止める・起こし直す」の `container start`、バージョンを替えるなら「バージョンを上げる」です。`container system start` の後に打ちます。

```sh
container image pull ghcr.io/uraitakahito/glossary-view:latest
container run -d --name glossary-view -p 127.0.0.1:8826:8826 -m 200M -c 1 -e GLOSSARY_VIEW_UPSTREAM_URL=http://glossary-server.box:8080 ghcr.io/uraitakahito/glossary-view:latest
```

- glossary-server より先に起こしてもかまいません（起きる時には聞きません）。

`latest` は、いちばん新しいバージョン（rc でない）を指す名で、バージョンを出すたびに、release の workflow が終わった時に替わります。バージョンを決めて起こすなら、`latest` を `v<version>`（例 `v0.1.0`）に替えて打ちます。起こしたバージョンは「確かめる」の 2 の `version` で見ます。

> [!WARNING]
> `-p` には必ず `127.0.0.1:` を書きます。`-p 8826:8826` と書くと LAN に開きます。

## 止める・起こし直す

```sh
container stop glossary-view
container start glossary-view
```

- host を起こし直すと止まったままになります。`container system start` の後に `container start glossary-view` を打ち、「確かめる」をします。

<!-- 前の見出しの字を指す link（`#版を上げる`）が切れないように、前の anchor を残す。 -->
<a id="版を上げる"></a>

## バージョンを上げる

新しいバージョンは、GitHub の [release](https://github.com/uraitakahito/glossary-view/releases) に出ます。data を持たないので、写しも移行も要りません。止めてから起こすまでの間は、画面が開けません。

1. 今のバージョンを見る: `curl -fsS http://127.0.0.1:8826/healthz` の `version`。
2. [CHANGELOG.md](https://github.com/uraitakahito/glossary-view/blob/main/CHANGELOG.md) の、今のバージョンより後から上げるバージョンまでの節を読みます。動かし方（image・設定・container の名・口）が変わるバージョンは、その節に書いてあります。替える物があれば、5 の命令をそれに合わせます。
3. image を取り、digest を見ます:

   ```sh
   container image pull ghcr.io/uraitakahito/glossary-view:latest
   container image inspect ghcr.io/uraitakahito/glossary-view:latest | grep -o '"digest" *: *"sha256:[0-9a-f]*"'   # release の digest がこの中にあるか
   ```

   上げるバージョンを決めて取るなら、`latest` を `v<version>` に替えます（5 も同じ字にします）。release の digest は、`container image inspect` の `variants` の中の `digest` に出ます（`container image list` に出る digest は、Apple Container が付ける別の値です）。無ければ、起こしません。
4. 止めて消します:

   ```sh
   container stop glossary-view
   container delete glossary-view
   ```

5. 新しいバージョンで、「起こす」の `container run` を打ちます（3 で `v<version>` を取ったなら、末尾の `latest` も同じ字に替えます）。
6. 「確かめる」の 1〜5 をします。2 の `version` が上げたバージョンなら、上がっています。
7. 開いたままのブラウザの画面を読み込み直します。

## 戻す

前のバージョンで、「バージョンを上げる」の 3〜7 をします（data を持たないので、戻す物はありません）。3 と 5 の `latest` は戻す先のバージョン `v<version>` に替えます（`latest` はいちばん新しいバージョンを指すので、前のバージョンになりません）。

## 確かめる

1. `container list` で `glossary-view` が `running`。
2. `curl -fsS http://127.0.0.1:8826/healthz` が `{"now":"…","status":"ok","version":"<version>","web":"built"}` の中身を返す（`version` が起こしたバージョン。**`web` が `built`**: 埋め込んだ絵の画面が build した物。`placeholder` なら、絵の画面の入っていない image）。これは glossary-view 自身が生きているかで、glossary-server には聞きません。
3. `lsof -nP -iTCP:8826 -sTCP:LISTEN` が `127.0.0.1:8826` だけを出す（`*:` で始まる行があれば LAN に開いている）。
4. ブラウザで `http://127.0.0.1:8826/` を開き、用語集の一覧が出る（[画面](screen.md)）。「用語集を読めません」と出る時は、聞く先（`GLOSSARY_VIEW_UPSTREAM_URL`）と、glossary-server が起きているかを見ます。何も出ない時は、`container logs glossary-view` を読みます。起きた時の行は `glossary-view <version> listen=0.0.0.0:8826 upstream=http://glossary-server.box:8080` です。画面が 403 になる時は、断った要求の行（`refused`）に訳が出ます。
5. ブラウザで `http://127.0.0.1:8826/stars` を開き、絵の画面（[画面](screen.md) の「絵の画面」）が出る。「絵の画面を起こせません」と出る時は、その後ろの訳を読みます（ブラウザが WebAssembly を使えない、など）。絵の所に「WebGL2 を使えない」と出る時は、横の一覧か、一覧の頁で読みます。

## 決まり

- **出すのは host の `127.0.0.1` だけ**: `-p` には必ず `127.0.0.1:` を書きます（上の「起こす」の注意）。container の中では `0.0.0.0:8826` で待ち受けますが、外へ出すのは host の `127.0.0.1:8826` だけです。
- **公開する写しは、作り物のデータから**: 頁・絵の画面・`/api/catalog` と `/api/flow` の答えには、読んだ glossary-server の用語が出ます。本・README・PR に載せる答えの例と画面の写しは、作り物の用語に向けた画面から作ります（下の「手元で試す」の作り物の上流）。動かしている glossary-server に向けた答えと画面は、本物の用語（公開しない用語集を含む）が出るので、公開する所に載せません。

## 手元で試す

手元で試す時は、port `33826` で起こします（`8826` は、動かしているサービスの port）。

```sh
ci/build-web.sh   # 絵の画面を WebAssembly にして、サーバーが埋め込む置き場（crates/server/web/）に置く
GLOSSARY_VIEW_LISTEN=127.0.0.1:33826 cargo run --bin glossary-view-server
```

ブラウザで `http://127.0.0.1:33826/` を開くと、聞く先（既定は `http://127.0.0.1:8815`）の用語集の一覧が出ます。`http://127.0.0.1:33826/stars` は絵の画面です。止めるのは Ctrl-C です。`ci/build-web.sh` を流さずに起こすと、絵の画面の代わりの物が埋め込まれ、`/stars` には「絵の画面を起こせません」の字が出ます（一覧と用語の頁は、そのまま出ます）。`/healthz` の `web` の欄で、どちらかが分かります（`built` か `placeholder`）。絵の画面の下の帯の許しの文（`/licenses/…`）は、image の中だけに在る file なので、手元では 404 です。

```sh
curl -s http://127.0.0.1:33826/healthz
# {"now":"…","status":"ok","version":"0.1.0","web":"built"}
```

起きた時の記録の行には、バージョンと待ち受ける所と聞く先が出ます。

```text
glossary-view 0.1.0 listen=127.0.0.1:33826 upstream=http://127.0.0.1:8815
```

絵の画面が読む答えは、`/api/catalog`（流れは `/api/flow`）で見られます（[画面が読む API](api.md)。聞く先を読めない時は 503 で、読めなかった訳）。

```sh
curl -s http://127.0.0.1:33826/api/catalog
# {"glossaries":[…],"terms":[…],"links":[…],"stale":null}
```

本物の用語を出さずに画面を見る時は、作り物の上流（`e2e/stub.mjs`。Node が要ります）を起こし、そこに向けます（公開する写しも、ここから撮ります）。

```sh
STUB_LISTEN=127.0.0.1:33815 node e2e/stub.mjs   # 別の terminal で
GLOSSARY_VIEW_LISTEN=127.0.0.1:33826 GLOSSARY_VIEW_UPSTREAM_URL=http://127.0.0.1:33815 cargo run --bin glossary-view-server
```

image で試す時は、手元で `Containerfile` から作り、release の image の代わりに、その名で起こします（container の名と host の port も、動かしている物と分けます）。

```sh
container build -t glossary-view:dev -f Containerfile .
container run -d --name glossary-view-dev -p 127.0.0.1:33826:8826 -m 200M -c 1 glossary-view:dev
```

- 手元で作った image は、手元だけで使います。registry には置きません（出すのは release の workflow だけ。[release を出す](release.md)）。
- 試し終えたら、`container stop glossary-view-dev` と `container delete glossary-view-dev` で片付けます。
