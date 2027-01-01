$version: "2"

// glossary-server の API の定義。server の骨（crates/glossary-server-sdk/）を、ここから ci/gen.sh で作る。
// 呼ぶ側（CLI・画面）の client も、この定義から作る（画面は release の tag の定義から）。
// 読む操作・token の主体を返す GetCaller・書く操作（提案・承認・用語集を作る）を持つ。
namespace dev.glossaryserver

use aws.protocols#restJson1
use smithy.test#httpRequestTests
use smithy.test#httpResponseTests
use smithy.framework#ValidationException

/// 用語集の正本を持つサーバー。
///
/// - URL は `http://127.0.0.1:8815/`。
/// - 読む口に出るのは、承認された文だけ。用語の版は小数 1 桁の字（`0.3`・`2.0`）で、承認 1 つごとに 0.1 上がる。
/// - 一覧は `maxResults`（1〜100。既定 50）と `nextToken` でページを送る。`nextToken` は、同じ絞りの前の答えの物を渡す（読めなければ 400）。
/// - 読む操作に token は要らない。token の要る操作には `Authorization: Bearer <IdP の access token>` を付ける（無い・受けられない時は 401）。
///   token の確かめと権限の判定（authzdesk）ができない時は、許さずに 503 で断る。
/// - 正本（読む口の文）を替えるのは、承認された提案だけ（用語集を作る事のほかは、全て提案を通す）。書く操作は、id と名を呼ぶ側が
///   決めるので、同じ要求の送り直しは同じ結果になる（2 重に書かれない）。
/// - 受けるのは、`Host` が 127.0.0.1・localhost の要求だけ。`Origin` の付いた書く要求も断る（どちらも 403）。
/// - 本文を読めない時は、どの操作も 400（型は `SerializationException`）。
/// - 本文は 4 MiB まで（413）。5 秒で答えられなければ 503。
/// - 誤りの答えは、header `X-Amzn-Errortype` に型の名、本文に `{"message": …}`。
@restJson1
@httpBearerAuth
@auth([])
@title("glossary-server")
service GlossaryServer {
    version: "2027-01-01"
    operations: [
        GetHealth
        ListGlossaries
        GetGlossary
        ListGlossaryRevisions
        ListTerms
        GetTerm
        ListTermRevisions
        GetTermRevision
        SearchTerms
        GetCaller
        CreateGlossary
        ListProposals
        GetProposal
        PutProposal
        WithdrawProposal
        ApproveProposal
        RejectProposal
    ]
    errors: [
        Forbidden
        PayloadTooLarge
        InternalError
        Unavailable
    ]
}

// ---- 共通の形 ----

/// 時刻（RFC 3339）。
@timestampFormat("date-time")
timestamp DateTime

/// 用語集の名（英小文字・数字・`-`。頭は英小文字か数字。63 字まで）。
@pattern("^[a-z0-9][a-z0-9-]{0,62}$")
string GlossaryName

/// 用語の名（用語集の中で 1 つ。形は用語集の名と同じ。docs の見出しの id になる）。
@pattern("^[a-z0-9][a-z0-9-]{0,62}$")
string TermName

/// 用語の FQN（`<用語集の名>.<用語の名>`）。
@pattern("^[a-z0-9][a-z0-9-]{0,62}\\.[a-z0-9][a-z0-9-]{0,62}$")
string TermFqn

/// 用語の版（小数 1 桁。`0.3`・`2.0`）。
@pattern("^(0|[1-9][0-9]{0,7})\\.[0-9]$")
string TermVersion

/// 表示名。
@length(min: 1, max: 200)
string DisplayName

/// 説明（Markdown）。
@length(max: 100000)
string Description

/// 別名 1 つ。
@length(min: 1, max: 200)
string Synonym

/// 別名の並び。
@length(max: 50)
list Synonyms {
    member: Synonym
}

/// 用語の状態。読む口に出るのは承認された版だけなので、いつも `Approved`。
@pattern("^Approved$")
string TermStatus

/// 版の出どころ。`import` は取り込み、`create` は用語集を作った時、`proposal` は承認された提案。
@pattern("^(import|create|proposal)$")
string RevisionSource

/// 用語集の版の番号（1 から）。
@range(min: 1)
integer GlossaryRevisionNumber

/// 1 ページの数。
@range(min: 1, max: 100)
integer MaxResults

/// 次のページの印。
@length(min: 1, max: 200)
string NextToken

/// 探す字。
@length(min: 1, max: 200)
string SearchQuery

/// 用語集。
structure Glossary {
    @required
    name: GlossaryName

    @required
    displayName: DisplayName

    @required
    description: Description

    /// 今の版の番号。
    @required
    revision: GlossaryRevisionNumber

    /// 今の版になった時刻。
    @required
    updatedAt: DateTime
}

list Glossaries {
    member: Glossary
}

/// 用語集の版（表示名と説明の履歴）。
structure GlossaryRevision {
    @required
    glossary: GlossaryName

    @required
    revision: GlossaryRevisionNumber

    @required
    displayName: DisplayName

    @required
    description: Description

    @required
    source: RevisionSource

    @required
    createdAt: DateTime
}

list GlossaryRevisions {
    member: GlossaryRevision
}

/// 用語の欄（今の用語と、版の履歴に共通）。
@mixin
structure TermFields {
    @required
    fullyQualifiedName: TermFqn

    @required
    glossary: GlossaryName

    @required
    name: TermName

    @required
    displayName: DisplayName

    @required
    description: Description

    @required
    synonyms: Synonyms

    @required
    status: TermStatus

    @required
    version: TermVersion
}

/// 用語（今の承認された版）。
structure Term with [TermFields] {
    /// 今の版になった時刻。
    @required
    updatedAt: DateTime
}

list Terms {
    member: Term
}

/// 用語の版 1 つ。
structure TermRevision with [TermFields] {
    /// 消した版か（消した用語は、今の用語の一覧に出ない。戻すと、次の版で `false` になる）。
    @required
    deleted: Boolean

    @required
    source: RevisionSource

    @required
    createdAt: DateTime
}

list TermRevisions {
    member: TermRevision
}

// ---- 誤り ----

/// 受けない要求（`Host` が 127.0.0.1・localhost でない要求・browser の中のページからの書く要求）。どの操作の前でも効く。
/// 書く操作では、権限が無い・自分の提案を承認しようとした・他人の提案を取り下げようとした時にも返す。
@error("client")
@httpError(403)
structure Forbidden {
    @required
    message: String
}

/// 本文が上限より大きい。どの操作の前でも効く。
@error("client")
@httpError(413)
structure PayloadTooLarge {
    @required
    message: String
}

/// 名指した用語集・用語・版が無い。
@error("client")
@httpError(404)
structure NotFound {
    @required
    message: String
}

/// server の中で失敗した。訳は server の記録に書き、答えの `message` は決まった字にする。
@error("server")
@httpError(500)
structure InternalError {
    @required
    message: String
}

/// token が無い・受けられない（形・署名・発行元・期限・app client のどれかが合わない）。
@error("client")
@httpError(401)
structure Unauthorized {
    @required
    message: String
}

/// 混んでいる・時間がかかりすぎた・token の確かめか権限の判定ができない（IdP・authzdesk に届かない。設定が無い）。
/// 少し待って送り直す。判定できない時は「許さない」とは違い、許すとも許さないとも言っていない。
@error("server")
@httpError(503)
@retryable
structure Unavailable {
    @required
    message: String
}

/// 今の状態と合わない（もとにした版が替わった・もう決めが在る・同じ id や名の別の物が在る・用語がもう在る／無い）。
@error("client")
@httpError(409)
structure Conflict {
    @required
    message: String
}

// ---- 動いているか ----

/// 動いているかと、glossary-server の今の時刻。ほかのサービス（IdP・authzdesk）が動いているかは見ない。
// 試験の例の id は、ほかの repo の定義と 1 度に build する所（呼ぶ側の client の生成）で重ならないよう、頭に GlossaryServer を付ける。
@readonly
@http(method: "GET", uri: "/healthz")
@httpRequestTests([
    {
        id: "GlossaryServerGetHealthRequest"
        documentation: "本文も引数も無い"
        protocol: restJson1
        method: "GET"
        uri: "/healthz"
    }
])
@httpResponseTests([
    {
        id: "GlossaryServerGetHealthResponse"
        documentation: "状態・バージョン・今の時刻を返す"
        protocol: restJson1
        code: 200
        headers: { "Content-Type": "application/json" }
        body: """
            {"status":"ok","version":"0.1.0","now":"2026-12-26T00:00:00Z"}"""
        bodyMediaType: "application/json"
        params: { status: "ok", version: "0.1.0", now: 1798243200 }
    }
])
@tags(["動いているか"])
operation GetHealth {
    input := {}

    output := {
        /// いつも `ok`。
        @required
        status: String

        /// glossary-server のバージョン。
        @required
        version: String

        /// glossary-server の今の時刻。
        @required
        now: DateTime
    }
}

// ---- 用語集 ----

/// 用語集の一覧（名の順）。
@readonly
@http(method: "GET", uri: "/api/glossaries")
@paginated(inputToken: "nextToken", outputToken: "nextToken", pageSize: "maxResults", items: "glossaries")
@httpRequestTests([
    {
        id: "GlossaryServerListGlossariesRequest"
        documentation: "ページの数を付ける"
        protocol: restJson1
        method: "GET"
        uri: "/api/glossaries"
        queryParams: ["maxResults=10"]
        params: { maxResults: 10 }
    }
])
@tags(["用語集"])
operation ListGlossaries {
    input := {
        @httpQuery("maxResults")
        maxResults: MaxResults

        @httpQuery("nextToken")
        nextToken: NextToken
    }

    output := {
        @required
        glossaries: Glossaries

        /// 次のページが在る時だけ。
        nextToken: NextToken
    }

    errors: [
        ValidationException
    ]
}

/// 用語集 1 つ。
@readonly
@http(method: "GET", uri: "/api/glossaries/{glossary}")
@tags(["用語集"])
operation GetGlossary {
    input := {
        @required
        @httpLabel
        glossary: GlossaryName
    }

    output := {
        @required
        glossary: Glossary
    }

    errors: [
        ValidationException
        NotFound
    ]
}

/// 用語集の版の履歴（新しい順）。
@readonly
@http(method: "GET", uri: "/api/glossaries/{glossary}/revisions")
@paginated(inputToken: "nextToken", outputToken: "nextToken", pageSize: "maxResults", items: "revisions")
@tags(["用語集"])
operation ListGlossaryRevisions {
    input := {
        @required
        @httpLabel
        glossary: GlossaryName

        @httpQuery("maxResults")
        maxResults: MaxResults

        @httpQuery("nextToken")
        nextToken: NextToken
    }

    output := {
        @required
        revisions: GlossaryRevisions

        /// 次のページが在る時だけ。
        nextToken: NextToken
    }

    errors: [
        ValidationException
        NotFound
    ]
}

/// 用語集を作る（ただ 1 つ、提案を通らない書く操作）。組の管理者（`can_manage`）が要る。
/// 先に、authzdesk にその用語集の区分を登録しておく（登録の無い用語集は、誰にも作れない）。
/// 同じ名・同じ表示名と説明で、同じ主体が送り直せば、初めの用語集を返す。同じ名の別の用語集が在れば 409。
@idempotent
@auth([httpBearerAuth])
@http(method: "PUT", uri: "/api/glossaries/{glossary}")
@tags(["用語集"])
operation CreateGlossary {
    input := {
        @required
        @httpLabel
        glossary: GlossaryName

        @required
        displayName: DisplayName

        @required
        description: Description
    }

    output := {
        @required
        glossary: Glossary
    }

    errors: [
        ValidationException
        Unauthorized
        Conflict
    ]
}

// ---- 用語 ----

/// 用語集の用語の一覧（名の順。消した用語は出ない）。
@readonly
@http(method: "GET", uri: "/api/glossaries/{glossary}/terms")
@paginated(inputToken: "nextToken", outputToken: "nextToken", pageSize: "maxResults", items: "terms")
@httpRequestTests([
    {
        id: "GlossaryServerListTermsRequest"
        documentation: "用語集を名指し、ページの数を付ける"
        protocol: restJson1
        method: "GET"
        uri: "/api/glossaries/example/terms"
        queryParams: ["maxResults=10"]
        params: { glossary: "example", maxResults: 10 }
    }
])
@tags(["用語"])
operation ListTerms {
    input := {
        @required
        @httpLabel
        glossary: GlossaryName

        @httpQuery("maxResults")
        maxResults: MaxResults

        @httpQuery("nextToken")
        nextToken: NextToken
    }

    output := {
        @required
        terms: Terms

        /// 次のページが在る時だけ。
        nextToken: NextToken
    }

    errors: [
        ValidationException
        NotFound
    ]
}

/// 用語 1 つ（今の承認された版）。消した用語は 404。
@readonly
@http(method: "GET", uri: "/api/glossaries/{glossary}/terms/{term}")
@httpResponseTests([
    {
        id: "GlossaryServerGetTermResponse"
        documentation: "用語の欄と版の字を返す"
        protocol: restJson1
        code: 200
        headers: { "Content-Type": "application/json" }
        body: """
            {"term":{"fullyQualifiedName":"example.sample-term","glossary":"example","name":"sample-term","displayName":"見本の用語","description":"作り物の説明。","synonyms":["見本"],"status":"Approved","version":"0.3","updatedAt":"2026-12-26T00:00:00Z"}}"""
        bodyMediaType: "application/json"
        params: {
            term: {
                fullyQualifiedName: "example.sample-term"
                glossary: "example"
                name: "sample-term"
                displayName: "見本の用語"
                description: "作り物の説明。"
                synonyms: ["見本"]
                status: "Approved"
                version: "0.3"
                updatedAt: 1798243200
            }
        }
    }
])
@tags(["用語"])
operation GetTerm {
    input := {
        @required
        @httpLabel
        glossary: GlossaryName

        @required
        @httpLabel
        term: TermName
    }

    output := {
        @required
        term: Term
    }

    errors: [
        ValidationException
        NotFound
    ]
}

/// 用語の版の履歴（新しい順。消した版も出る）。
@readonly
@http(method: "GET", uri: "/api/glossaries/{glossary}/terms/{term}/revisions")
@paginated(inputToken: "nextToken", outputToken: "nextToken", pageSize: "maxResults", items: "revisions")
@tags(["用語"])
operation ListTermRevisions {
    input := {
        @required
        @httpLabel
        glossary: GlossaryName

        @required
        @httpLabel
        term: TermName

        @httpQuery("maxResults")
        maxResults: MaxResults

        @httpQuery("nextToken")
        nextToken: NextToken
    }

    output := {
        @required
        revisions: TermRevisions

        /// 次のページが在る時だけ。
        nextToken: NextToken
    }

    errors: [
        ValidationException
        NotFound
    ]
}

/// 用語の版 1 つ。
@readonly
@http(method: "GET", uri: "/api/glossaries/{glossary}/terms/{term}/revisions/{version}")
@tags(["用語"])
operation GetTermRevision {
    input := {
        @required
        @httpLabel
        glossary: GlossaryName

        @required
        @httpLabel
        term: TermName

        @required
        @httpLabel
        version: TermVersion
    }

    output := {
        @required
        revision: TermRevision
    }

    errors: [
        ValidationException
        NotFound
    ]
}

/// 用語を探す。`q` の字を、名・表示名・別名・説明のどれかに含む用語（英字は大文字・小文字を問わない）を、FQN の順に返す。
/// `glossary` を付けると、その用語集の中だけを探す。消した用語は出ない。
@readonly
@http(method: "GET", uri: "/api/terms")
@paginated(inputToken: "nextToken", outputToken: "nextToken", pageSize: "maxResults", items: "terms")
@tags(["用語"])
operation SearchTerms {
    input := {
        @required
        @httpQuery("q")
        q: SearchQuery

        @httpQuery("glossary")
        glossary: GlossaryName

        @httpQuery("maxResults")
        maxResults: MaxResults

        @httpQuery("nextToken")
        nextToken: NextToken
    }

    output := {
        @required
        terms: Terms

        /// 次のページが在る時だけ。
        nextToken: NextToken
    }

    errors: [
        ValidationException
    ]
}

// ---- 提案と決め ----

/// 提案の id。呼ぶ側が決める（UUID など。同じ id の同じ提案を送り直しても、提案は 1 つ）。
@pattern("^[A-Za-z0-9][A-Za-z0-9_-]{7,63}$")
string ProposalId

/// 提案の種類。
enum ProposalKind {
    /// 用語を作る。
    TERM_CREATE = "term_create"
    /// 用語の表示名・説明・別名を直す。
    TERM_UPDATE = "term_update"
    /// 用語を消す（読む口から消える。版の履歴には残る）。
    TERM_DELETE = "term_delete"
    /// 消した用語を戻す（消す前の文で）。
    TERM_RESTORE = "term_restore"
    /// 用語集の表示名と説明を直す。
    GLOSSARY_UPDATE = "glossary_update"
}

/// 提案の状態。
enum ProposalStatus {
    /// 承認待ち。
    PENDING = "pending"
    APPROVED = "approved"
    REJECTED = "rejected"
    /// 出した者が取り下げた。
    WITHDRAWN = "withdrawn"
}

/// 提案の訳・決めの添え書き。
@length(min: 1, max: 2000)
string Comment

/// 名乗りの添え書き（共用の利用者で出す時に、どのメンバーが出したかを書く。server は確かめない）。
@length(min: 1, max: 200)
string ProposerNote

/// 提案・決めをした者（IdP の利用者）。
structure Actor {
    @required
    subject: Subject

    /// IdP の利用者の名（token の `username`）。
    @required
    username: String

    /// token の発行元。
    @required
    issuer: String
}

/// 提案の中身（出す時に書く欄）。
@mixin
structure ProposalFields {
    @required
    glossary: GlossaryName

    @required
    kind: ProposalKind

    /// 用語の名。`glossary_update` では書かない。ほかでは要る。
    term: TermName

    /// もとにした用語の版（今の版）。`term_update`・`term_delete`・`term_restore` で要る。承認の時に版が替わっていれば、承認できない（409）。
    baseVersion: TermVersion

    /// もとにした用語集の版の番号（今の版）。`glossary_update` で要る。
    baseRevision: GlossaryRevisionNumber

    /// 提案する表示名。`term_create`・`term_update`・`glossary_update` で要る。
    displayName: DisplayName

    /// 提案する説明。`term_create`・`term_update`・`glossary_update` で要る。
    description: Description

    /// 提案する別名。`term_create`・`term_update` で要る（無ければ空の並び）。
    synonyms: Synonyms

    /// 提案の訳。
    @required
    reason: Comment

    note: ProposerNote
}

/// 決め（承認・却下・取り下げ）。
structure Decision {
    @required
    outcome: ProposalStatus

    @required
    decider: Actor

    comment: Comment

    /// 承認でできた用語の版。
    resultVersion: TermVersion

    /// 承認でできた用語集の版の番号。
    resultRevision: GlossaryRevisionNumber

    @required
    createdAt: DateTime
}

/// 提案。
structure Proposal with [ProposalFields] {
    @required
    id: ProposalId

    @required
    proposer: Actor

    @required
    createdAt: DateTime

    @required
    status: ProposalStatus

    /// 決めが在る時だけ。
    decision: Decision
}

list Proposals {
    member: Proposal
}

/// 提案の一覧（新しい順）。token は要らない。
@readonly
@http(method: "GET", uri: "/api/proposals")
@paginated(inputToken: "nextToken", outputToken: "nextToken", pageSize: "maxResults", items: "proposals")
@tags(["提案"])
operation ListProposals {
    input := {
        @httpQuery("glossary")
        glossary: GlossaryName

        /// 用語の名（`glossary` と一緒に書く）。
        @httpQuery("term")
        term: TermName

        @httpQuery("status")
        status: ProposalStatus

        @httpQuery("maxResults")
        maxResults: MaxResults

        @httpQuery("nextToken")
        nextToken: NextToken
    }

    output := {
        @required
        proposals: Proposals

        /// 次のページが在る時だけ。
        nextToken: NextToken
    }

    errors: [
        ValidationException
    ]
}

/// 提案 1 つ。token は要らない。
@readonly
@http(method: "GET", uri: "/api/proposals/{id}")
@tags(["提案"])
operation GetProposal {
    input := {
        @required
        @httpLabel
        id: ProposalId
    }

    output := {
        @required
        proposal: Proposal
    }

    errors: [
        ValidationException
        NotFound
    ]
}

/// 提案を出す。その用語集の `can_edit` が要る。提案だけでは、読む口の文は替わらない。
///
/// - id は呼ぶ側が決める。同じ id・同じ中身・同じ主体の送り直しは、初めの提案を返す。同じ id の別の提案は 409。
/// - 種類ごとに要る欄が違う（欄の説明）。合わなければ 400。
/// - 今の状態と合わなければ 409: もとにした版が今の版でない・作る用語がもう在る（消した用語は `term_restore` で戻す）・
///   直す／消す用語が無い・戻す用語が消えていない。
@idempotent
@auth([httpBearerAuth])
@http(method: "PUT", uri: "/api/proposals/{id}")
@tags(["提案"])
operation PutProposal {
    input := with [ProposalFields] {
        @required
        @httpLabel
        id: ProposalId
    }

    output := {
        @required
        proposal: Proposal

        /// 知らせ（出した者が、この用語集の承認もできる時: 自分の提案は自分では承認できない）。
        notice: String
    }

    errors: [
        ValidationException
        Unauthorized
        NotFound
        Conflict
    ]
}

/// 決めに添える物。
@mixin
structure DecisionInput {
    @required
    @httpLabel
    id: ProposalId

    comment: Comment
}

/// 自分の提案を取り下げる。その用語集の `can_edit` が要る。出した者（同じ発行元の同じ `sub` か、同じ利用者の名）だけができる（ほかは 403）。
/// もう取り下げてあれば、その提案を返す。承認・却下の済んだ提案は 409。
@idempotent
@auth([httpBearerAuth])
@http(method: "POST", uri: "/api/proposals/{id}/withdraw")
@tags(["提案"])
operation WithdrawProposal {
    input := with [DecisionInput] {}

    output := {
        @required
        proposal: Proposal
    }

    errors: [
        ValidationException
        Unauthorized
        NotFound
        Conflict
    ]
}

/// 提案を承認する。承認の関係（設定。初めは `can_manage`）が要る。承認すると、読む口の文が替わる（用語の版は 0.1 上がり、作った用語は 0.1）。
///
/// - **提案を出した者は承認できない**（403）。同じ発行元の同じ `sub` でも、同じ利用者の名でも断る。
/// - もとにした版が今の版でなければ 409（出し直す）。
/// - 同じ者がもう承認してあれば、その提案を返す。ほかの決めが在れば 409。
@idempotent
@auth([httpBearerAuth])
@http(method: "POST", uri: "/api/proposals/{id}/approve")
@tags(["提案"])
operation ApproveProposal {
    input := with [DecisionInput] {}

    output := {
        @required
        proposal: Proposal
    }

    errors: [
        ValidationException
        Unauthorized
        NotFound
        Conflict
    ]
}

/// 提案を却下する。承認の関係が要る。読む口の文は替わらない。同じ者がもう却下してあれば、その提案を返す。ほかの決めが在れば 409。
@idempotent
@auth([httpBearerAuth])
@http(method: "POST", uri: "/api/proposals/{id}/reject")
@tags(["提案"])
operation RejectProposal {
    input := with [DecisionInput] {}

    output := {
        @required
        proposal: Proposal
    }

    errors: [
        ValidationException
        Unauthorized
        NotFound
        Conflict
    ]
}

// ---- 自分 ----

/// IdP の利用者の主体（`user:idp/<sub>`。authzdesk の主体と同じ字）。
@length(min: 10, max: 264)
@pattern("^user:idp/[A-Za-z0-9._@+-]+$")
string Subject

/// token の主体が、用語集 1 つにできる事。
structure CallerGlossary {
    @required
    glossary: GlossaryName

    /// 提案を出せる（authzdesk の `can_edit`）。
    @required
    canPropose: Boolean

    /// 提案を承認・却下できる（authzdesk の、設定で決めた関係。初めは `can_manage`）。自分の出した提案は、これが真でも承認できない。
    @required
    canApprove: Boolean
}

list CallerGlossaries {
    member: CallerGlossary
}

/// token の主体と、用語集ごとにできる事（名の順）。CLI と画面が、出す操作を決めるのに使う。
/// できる事は、問われるたびに authzdesk に訊く（控えない）。訊けなければ 503。
@readonly
@auth([httpBearerAuth])
@http(method: "GET", uri: "/api/caller")
@tags(["自分"])
operation GetCaller {
    input := {}

    output := {
        @required
        subject: Subject

        /// IdP の利用者の名（token の `username`。これの無い token は 401）。
        @required
        username: String

        /// token の発行元（`iss`）。
        @required
        issuer: String

        @required
        glossaries: CallerGlossaries
    }

    errors: [
        Unauthorized
    ]
}
