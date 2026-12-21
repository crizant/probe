# CLI

The `probe` CLI does not prompt for input and separates command output on stdout from human
diagnostics on stderr. Add `--json` to commands that return data or structured errors.

## Human-readable tables

`request list`, `folder list`, `environment list`, `request variables`, HTTP/GraphQL
response summaries, and the headers/path/query sections of `request get` use
space-aligned columns measured in terminal display cells, including CJK characters.
Each item stays on one line. Long values end with `…`; selectors and folder parent
selectors truncate in the middle to retain both ends. CSI/OSC ANSI escape sequences
are stripped in full. Control characters, bidi controls, and Unicode line/paragraph
separators become spaces in these tables.

Tables adapt to stdout's terminal width. Redirected output or unavailable terminal
size uses a deterministic 120-column limit. `COLUMNS` is deliberately ignored.
Piped human output is space-aligned and may be truncated; scripts should use
`--json` for structured, complete values instead of parsing human tables.
Selectors and folder parent selectors are capped at 28 columns,
request and folder names at 36, and environment and variable names at 32. The
URL, EXTENDS, USED IN, STATUS, and VALUE columns use the available space. Names in
request detail tables are capped at 32 columns; STATE retains disabled markers.
Folder PARENT stays
within the same 28-column cap as SELECTOR. Narrow layouts
preserve compact type, method, and boolean columns before shrinking text; headers
are preserved where space permits. Extremely narrow terminals may truncate headers
and compact values too. JSON output retains full values and the same fields and order.

## Commands

```text
probe agent skill install [--force] [--json]
probe collection create <path> [--name <name>] [--json]
probe collection import postman <source.json> <destination> [--allow-partial] [--json]
probe collection import yaak <source> <destination> [--workspace <id>] [--allow-partial] [--json]
probe collection validate <path> [--json]
probe collection get <path> [--json]
probe collection set <path> [--summary <text>] [--docs <text>] [--docs-json <json>] [--json]
probe collection unset <path> [--summary] [--docs] [--json]
probe request list <path> [--json]
probe request get <path> <selector> [--environment <name>] [--strict-variables] [--json]
probe request variables <path> <selector> [--environment <name>] [--json]
probe request run <path> <selector> [--environment <name>] [--strict-variables] [--var <name=value>]... [--variant <title> | --variant-index <n>] [--secret-provider env] [--output <file>] [--show-headers] [--dry-run] [--assert <expr>]... [--no-assertions] [--send <text>]... [--max-messages <n>] [--timeout <seconds>] [--json]
probe request variant list <path|-> <selector> [--json]
probe request variant create <path> <selector> --title <title> [--body <json-object>] [--graphql-query <text>] [--graphql-variables <json-object-or-null>] [--graphql-operation-name <json-string-or-null>] [--graphql-extensions <json-object-or-null>] [--existing-title <title>] [--index <index>] [--select] [--json]
probe request variant rename <path> <selector> (--variant <title> | --variant-index <n>) --title <new-title> [--json]
probe request variant duplicate <path> <selector> (--variant <title> | --variant-index <n>) [--title <new-title>] [--select] [--json]
probe request variant select <path> <selector> (--variant <title> | --variant-index <n>) [--json]
probe request variant reorder <path> <selector> (--variant <title> | --variant-index <n>) --index <index> [--json]
probe request variant delete <path> <selector> (--variant <title> | --variant-index <n>) [--json]
probe request variant collapse <path> <selector> [--variant <title> | --variant-index <n>] [--json]
probe request set <path> <selector> [--name <name>] [--method <method>] [--url <url>] [--description <text>] [--description-json <json>] [--docs <text>] [--headers <json-array-or-null>] [--query-parameters <json-array-or-null>] [--path-parameters <json-array-or-null>] [--body <json-object-or-null>] [--auth <json-or-null>] [--graphql-query <text>] [--graphql-variables <json-object-or-null>] [--graphql-operation-name <json-string-or-null>] [--graphql-extensions <json-object-or-null>] [--json]
probe request unset <path> <selector> [--description] [--docs] [--json]
probe request create <path> --name <name> [--parent <folder>] [--index <index>] [--method <method>] [--url <url>] [--type http|graphql] [--headers <json-array-or-null>] [--query-parameters <json-array-or-null>] [--path-parameters <json-array-or-null>] [--body <json-object-or-null>] [--auth <json-or-null>] [--graphql-query <text>] [--graphql-variables <json-object-or-null>] [--graphql-operation-name <json-string-or-null>] [--graphql-extensions <json-object-or-null>] [--json]
probe request import curl <workspace> --name <name> [--parent <folder>] [--index <index>] [--file <path>] [--json]
probe request rename <path> <selector> --name <name> [--json]
probe request delete <path> <selector> [--json]
probe request move <path> <selector> [--parent <folder>] [--index <index>] [--json]
probe request reorder <path> <selector> --index <index> [--json]
probe folder list <path> [--json]
probe folder get <path> <selector> [--json]
probe folder set <path> <selector> [--description <text>] [--description-json <json>] [--docs <text>] [--docs-json <json>] [--json]
probe folder unset <path> <selector> [--description] [--docs] [--json]
probe folder create <path> --name <name> [--parent <folder>] [--index <index>] [--json]
probe folder rename <path> <selector> --name <name> [--json]
probe folder delete <path> <selector> [--json]
probe folder move <path> <selector> [--parent <folder>] [--index <index>] [--json]
probe folder reorder <path> <selector> --index <index> [--json]
probe environment create <path> --name <name> [--extends <parent>] [--json]
probe environment list <path> [--json]
probe environment set <path> --environment <name> (--name <var> --value <value> | --description <text> | --description-json <json>) [--json]
probe environment unset <path> --environment <name> (--name <var> | --description) [--json]
probe environment delete <path> --environment <name> [--json]
probe environment rename <path> --environment <name> --name <new> [--json]
```

HTTP/GraphQL `request run` automatically uses the first enabled matching PEM or single-identity PKCS#12
client certificate from the selected environment's direct `clientCertificates`,
then collection `config.clientCertificates`. Requests using a client certificate
bypass all proxies, including explicit, environment and system proxies.
No new flag is required. For example,
`domain: localhost:8443` matches `https://localhost:8443/private`; relative
`certificateFilePath`, `privateKeyFilePath`, and `pkcs12FilePath` resolve from the workspace base
directory after interpolation. Certificate domain, path, and passphrase strings
accept Probe environment variables, `--var` overrides, and secret variables.
`--dry-run` does not resolve secrets used only by certificates, read identity
files, or decrypt keys. Variables and `--var` overrides can resolve a domain to a
broad pattern such as `*.com`, so control those values carefully. A domain that
resolves to an empty or whitespace-only string silently matches nothing.
PEM and single-identity PKCS#12 (`pkcs12FilePath`, `.p12`/`.pfx`) execute through
the same transport. PKCS#12 supports modern PBES2/PBKDF2 AES-CBC exports; legacy
PBE encryption is unsupported. Multiple distinct private keys require future identity
selection support. Certificate inheritance through `extends` remains unsupported.
Matching and redirect rules are specified in
[Architecture](ARCHITECTURE.md#client-certificates-for-http-and-graphql).

For example, a password-protected PKCS#12 identity uses the native OpenCollection
fields and the existing `certPassword` environment variable or secret:

```yaml
config:
  clientCertificates:
    - domain: api.example.com
      type: pkcs12
      pkcs12FilePath: ./certs/client.p12
      passphrase: "{{certPassword}}"
```

`agent skill install` installs the Probe agent skill in the current user's
`~/.agents/skills/probe/`, with `SKILL.md` and `references/cli.md`. Both the
canonical skill and this CLI reference are embedded in the executable, so the
installed files match that Probe CLI version without network access or a repository.
Identical installations succeed without writing files (`changed: false` in JSON).
Differing or incomplete existing installations return `agent_skill_exists` (exit 7);
use `--force` to replace only the two owned files, preserving other content.
Reinstall with `--force` after upgrading Probe to update the installed skill.
JSON includes `installed: true`, `changed`, `path`, and `version` alongside
`schemaVersion`. `changed` is true for a new or updated installation and false
when the existing files already match.
Home resolution failures use `home_directory_unavailable` (exit 5); filesystem
failures use `persistence_error` (exit 7). Symlinked destinations are refused.
If an owned file changes during installation, the command returns
`agent_skill_modified` (exit 7).

`<path>` may be a bundled OpenCollection YAML file or an unbundled collection
directory containing `opencollection.yml` or `opencollection.yaml`.
`collection create` always writes a new bundled YAML file and refuses to overwrite
an existing path. A missing `.yml` extension is added. `--name` sets `info.name`;
otherwise the file stem is used. Stdin (`-`) is not accepted.

`collection import yaak` accepts either an official Yaak export JSON file (schemas
1–4) or a Yaak Directory/Git Sync directory. It converts one Yaak workspace through
the shared import adapter and writes a new bundled OpenCollection YAML file atomically.
The destination is never overwritten and stdin is not accepted. If a source contains
multiple workspaces, pass the exact Yaak workspace ID with `--workspace`; JSON errors
include the selectable IDs and names.

`collection import postman` accepts one official Postman Collection v2.0 or v2.1 JSON
file. It does not accept Postman environment exports, data dumps, or v3 YAML.
Collection variables are stored in a `Postman Collection Variables` OpenCollection
environment and the returned JSON names that environment when one was created.
`--workspace` is Yaak-only and is rejected for Postman imports.

Import is strict by default. Unsupported or unknown data returns
`unsupported_import` without creating the destination. `--allow-partial` explicitly
permits those omissions and returns every deterministic compatibility diagnostic in
`warnings`. Authentication kinds that OpenCollection can store are preserved even if
Probe's current HTTP engine cannot execute them; those appear as warning diagnostics,
not silent data loss.

`request import curl` imports one POSIX cURL command into an existing bundled or
unbundled workspace. An explicit, nonempty `--name` is required. Read the command
from piped or redirected stdin by default or from a UTF-8 file with `--file`;
file mode ignores stdin. When stdin is an interactive terminal and `--file` is
absent, import fails immediately with `invalid_arguments` (exit 2), explaining
how to pipe a cURL command or use `--file`. It does not wait for terminal input.
The workspace must be a filesystem path (`-` is rejected). Omit `--parent` to use
the root, or pass an exact folder selector from `folder list`. `--index` is a
zero-based sibling insertion position; omitting it appends. Existing requests
are preserved, and an existing unbundled destination file is never overwritten.

```bash
printf '%s\n' "curl 'https://api.example.com/users'" | \
  probe request import curl collection.yml --name 'List users' --json
probe request import curl ./workspace --name 'Create user' \
  --parent users --index 0 --file command.txt --json
```

Import parses literal input without evaluating shell commands, resolving variables,
reading files referenced by cURL options, or executing the request. The shared parser
supports one HTTP URL, method, ordered headers, inline bodies/cookies, Basic
credentials, and redirect/timeout settings. It conservatively rejects unsupported
options, shell expansions, malformed syntax, file bodies, and multiple URLs. All
supported fields are saved through one atomic request creation operation; parsing
failures never persist a partial request. Existing locking, modification checks,
and selector remaps are the same as for `request create`.

**Imported authorization headers, cookies, Basic credentials, request bodies, and
other literal secrets may be saved in plaintext OpenCollection YAML.** Review
commands before importing, protect the workspace, and replace literal credentials
with environment or secret references before sharing it. Import diagnostics and
success output do not echo the command, credentials, or body. Explicit `request get`
inspection returns stored values as usual.

Success uses the structural JSON contract with `operation: "import"`, `itemType:
"request"`, `selector`, `parent`, `index`, `previousSelector`, and `selectorRemaps`,
plus `schemaVersion`. Malformed or unsupported cURL and unreadable/non-UTF-8 command
files use `invalid_import` (exit 3); stdin read failures use `stdin_error` (exit 3).
Missing names and invalid options use `invalid_arguments` (exit 2). Workspace,
destination, and persistence errors retain the existing categories and exit codes.
Inspect the returned selector with `probe request get <workspace> <selector> --json`.

For `request get` and `request run`, `--environment <name>` selects an environment,
applies parent environments from `extends`, and interpolates variables in supported
request fields. Without it, `request get` returns the request as stored, including
unresolved `{{variable}}` expressions. That flag is not a write operation; use
`environment set` and `environment unset` to persist variable values.

By default, variables without an available value remain literal in `request get` and
`request run`, so `{{name}}` can intentionally be sent. Add `--strict-variables` to
either command to reject undefined or disabled variables with the stable
`missing_variable` error instead. Unavailable secret variables always fail.

`request variables` reports the interpolation variables referenced by a request and
their request locations. With `--environment`, it also reports whether each variable
is defined by the effective inherited environment and whether its declaration is a
secret. It never resolves values, reads secrets, accepts runtime `--var` values, or
executes the request.

HTTP and GraphQL `request run` resolve the request and execute it through the shared asynchronous HTTP
engine. Pressing Ctrl-C cancels the active execution. `--output <file>` writes the raw
response body to the specified path using bounded streaming; response metadata remains on
stdout. The destination is replaced only after the complete response has been written.
Human output shows the request method and effective URL from the built HTTP request
(after path/query parameters and URL normalization), a compact status/duration/size
table, and the response body:

```text
GET https://example.com/users

STATUS  TIME    SIZE
200 OK  128 ms  1.4 KiB

<response body>
```

`Final URL:` appears only when redirects change the effective URL
initially sent by the HTTP engine. Path/query parameters and URL normalization
alone do not show it. Response headers are hidden by default; add `--show-headers`
to include them under a `Headers` section title as `name: value` lines.
`--json` always includes response headers and is unaffected by this
flag. `--show-headers` does not change dry-run output.

Native WebSocket requests execute through the same `request run` command:

```bash
probe request run collection.yml path/to/socket
probe request run collection.yml path/to/socket --send "one" --send "two" --max-messages 1 --timeout 10 --json
probe request run collection.yml path/to/socket --send "hello" --send-binary "AAEC" --send "world"
printf 'AAEC\nAQID\n' | probe request run collection.yml path/to/socket --stdin-format binary
```

Human mode is an interactive streaming session. `Connected: <url>` reports opening,
`> text` reports an actual outbound Sent event, `< text` reports an inbound Received
event, and `Closed: remote` (or local/error) includes safe code/reason metadata when
present. Output flushes as events arrive. Stdin defaults to text: each line sends
one literal text message, including empty lines; line terminators are removed.
`--stdin-format text` explicitly selects this behavior. With `--stdin-format binary`,
each line is standard Base64 decoded into one binary message; an empty line sends
an empty binary message. Invalid Base64 reports `stdin_error` (exit 6), stops input,
and closes/drains the session using the same handling as a stdin read error. No
slash commands or persistent interactive input modes are interpreted. Input and
inbound events run concurrently.
EOF stops input without closing the connection, including after a workspace
supplied with path `-` consumes stdin. Explicit `--stdin-format` is rejected
with workspace path `-`, because that stdin stream is consumed by the workspace.
Ctrl-C requests normal local close and drains terminal events; a clean single
Ctrl-C disconnect exits 0, as does clean remote close. This is different from
HTTP/GraphQL Ctrl-C, which cancels execution with `request_cancelled` (exit 6).
Another Ctrl-C during WebSocket shutdown force-terminates the session and
returns `request_cancelled` (exit 6); Ctrl-C before connection also cancels with
exit 6. `--quiet` suppresses successful events but still reports errors.

Repeatable `--send <text>` queues literal text after opening, following the configured
initial message. Repeatable `--send-binary <BASE64>` decodes standard Base64 into
binary bytes. Text and binary arguments send in their command-line order: the example
above sends text `hello`, bytes `00 01 02`, then text `world`. Invalid `--send-binary`
input is an `invalid_arguments` error (exit 2) before connecting or sending anything.
The error identifies the invalid `--send-binary` value by its occurrence number
(counting binary arguments only) without echoing its contents.
These values do not undergo variable interpolation. Use the standard Base64 alphabet
(`+` and `/`), with `=` padding when required; whitespace and URL-safe Base64 are
rejected. Stdin uses the same decoding contract in binary format.
`--max-messages <n>` counts only inbound Received data messages, then requests normal
close and drains events. `--timeout <seconds>` bounds the CLI live run, including
connection time, and closes/drains an established session before returning
`request_timeout` (exit 6). Both numbers must be positive integers. This CLI bound
is separate from persisted WebSocket `settings.timeout`, the connection/handshake
limit. Shutdown itself is bounded by the application session close handshake.
`--send`, `--send-binary`, `--stdin-format`, `--max-messages`, and `--timeout` require
live WebSocket execution and are rejected for HTTP/GraphQL or `--dry-run`.
`--assert`, `--output`, and `--show-headers` are HTTP/GraphQL response options and are
rejected for live WebSocket execution.

Live WebSocket `--json` emits NDJSON: one compact versioned object per SessionEvent,
flushed immediately, without an array. Text newlines are escaped within each record.
For example:

```json
{"schemaVersion":1,"event":"opened","url":"wss://example.com/socket"}
{"schemaVersion":1,"event":"sent","data":{"type":"text","value":"hello"}}
{"schemaVersion":1,"event":"received","data":{"type":"binary","encoding":"base64","value":"AAEC"}}
{"schemaVersion":1,"event":"closed","origin":"remote","code":1000,"reason":""}
```

Terminal session errors produce an `event:"error"` record with the usual `error`
category/exitCode/message (and safe handshake status detail when available), followed
by the Closed record and nonzero exit. The CLI does not repeat that error. A CLI
wall-clock timeout adds a compact versioned CLI error record after shutdown only if
no terminal failure has already been reported; the first terminal error wins. Failures
before connection use the normal single JSON error document. Configuration failures
use `request_configuration` (exit 5), connection/close/keep-alive timeouts use
`request_timeout` (exit 6), and other session failures use `network_execution` (exit 6).
HTTP/GraphQL JSON and all `--dry-run --json` output remain single JSON documents.

Configured text/JSON/XML messages execute as text frames. The official OpenCollection
[WebSocket message schema](https://github.com/opencollection-dev/opencollection/blob/535a5c5803da7a3fe1d575fff23350b4a7c43c6a/packages/oc-schema/src/opencollection.schema.json)
and [types](https://github.com/opencollection-dev/opencollection/blob/535a5c5803da7a3fe1d575fff23350b4a7c43c6a/packages/oc-types/src/requests/websocket.ts)
define `binary` message data as a string without an encoding contract. Configured
binary messages therefore remain unsupported (`UnsupportedBinaryMessage`); Probe
does not assume that persisted data is Base64. Explicit runtime binary input through
the CLI and desktop is supported independently. Sent and received binary frames use
the existing Base64 representation: `> [binary/base64] AAEC` or
`< [binary/base64] AAEC` in human output and explicit Base64 data in NDJSON.
Reconnect and manual ping/pong commands are not available.

WebSocket dry runs show `WebSocket <url>` with safe secret placeholders. `request get`
shows the selected WebSocket message (JSON field `websocketMessage` with type/data),
while preserving HTTP/GraphQL fields. `request variables` uses human location
`WebSocket message` and JSON location `websocket_message`; HTTP body remains `body`.

`--dry-run` uses the same selector, environment, `--var`, and `--strict-variables`
resolution as a live run, including GraphQL-over-HTTP preparation, then exits without
opening a network connection. Text output is the resolved method and URL only; it does
not print headers, bodies, or secret values. `--json` returns the same resolved
`request` object as a live run, plus `"dryRun": true`, and omits `response`.
Unavailable secret variables still fail closed with `secret_variable_unavailable`.
`--dry-run` cannot be combined with `--output` or `--assert`.

### Response assertions

For a first walkthrough of expressions, operators, and expected values, see
[Write your first assertion](ASSERTIONS.md#write-your-first-assertion).

Live HTTP/GraphQL runs automatically evaluate the selected request's persisted
`runtime.assertions`. Disabled declarations remain in results but do not affect
success. `--no-assertions` skips only collection assertions. Dry runs never evaluate
them. No collection files are changed.

Add repeatable `--assert 'EXPRESSION OPERATOR [VALUE]'` checks:

```bash
probe request run . users --assert 'response.status equals 200'
probe request run . users --assert 'response.body.name equals "John Doe"'
probe request run . users --assert 'response.body.items.length greaterThan 0'
probe request run . users --assert 'response.body.deleted isNull'
probe request run . users --assert 'response.status equals {{expectedStatus}}' --var expectedStatus=200
```

The eight operators are `equals`, `notEquals`, `contains`, `notContains`,
`greaterThan`, `lessThan`, `isNull`, and `isNotNull`. The first two whitespace-separated
tokens are the expression and operator. One whitespace character separates the
operator from its value; every subsequent byte is retained, including whitespace,
quotes, and templates. Binary operators require a value separator; the remaining text may be empty or
whitespace-only, retaining string semantics (or use `""` for an empty string).
Unary operators need no value and ignore a supplied value.
[Assertion semantics](ASSERTIONS.md) defines supported paths and typed literals.
Malformed flag syntax returns `invalid_arguments` (exit 2) without echoing inputs.
Unsupported persisted expressions/operators or evaluation errors are assertion errors.

All active collection and CLI assertions must pass (AND). Evaluation runs after a
successful transport and before response redaction, using the request's environment,
`--var` overrides, workspace identity, and secret provider. Secret lookups, including
failures, are cached for the batch and shared with request/certificate resolution.
Transport and configuration errors retain their existing precedence and categories;
a failed exchange never evaluates assertions. Incomplete bodies error for JSON-body
checks, including when `--output` streams a large response. Status checks still work.
`--output` keeps its existing behavior and writes original bytes even if assertions
fail. Assertion checks do not read output files or retained body previews as complete JSON.

Failed or errored assertions use `assertion_failed` and exit 9. Success JSON adds
`assertions: [{source, index, outcome, error?}]`; failure uses the existing error
envelope with `error.details.assertions` and no top-level response. `source` is
`collection` or `cli`; `index` is the zero-based declaration position within that
source, including disabled collection declarations. Outcomes are `passed`, `failed`,
`disabled`, or `error`; errors include only a safe `category`. JSON assertion diagnostics
omit expressions, descriptions, and expected operands. JSON results may include
redacted, truncated actual observations, never resolved secrets.
Human output shows counts of passed, failed, errored, and disabled assertions.
`--quiet` suppresses successful output while retaining failure diagnostics and exit
codes. Runs with no assertions retain their existing output and exit behavior.
`--assert` is rejected for WebSocket and `--dry-run`.

### Breaking change from Probe v1.1.1

`--expect` has been removed. Replace `--expect status=200` with
`--assert 'response.status equals 200'`. The old `status=200|201` OR shorthand has
no direct replacement; repeated `--assert` flags mean AND. The `expectations` JSON
field and `expectation_failed` category are removed; use `assertions` and
`assertion_failed`. Exit code 9 is retained. Passing `--expect` produces a migration
error without echoing its value. Automatic collection assertion evaluation can also
change a previously successful run into exit 9; use `--no-assertions` to skip those
checks. This is a breaking change from v1.1.1, not a backward-compatible 1.x change.
The next release requires a major version bump under semver.

Probe supports OpenCollection-native GraphQL items (`info.type: graphql` with a `graphql` section).
Their protocol identity and body stay native when saved. At execution time Probe resolves the same
URL, headers, authentication, environment, and runtime variables used by HTTP requests, then prepares
a GraphQL-over-HTTP request for the shared HTTP engine. `POST` uses a JSON envelope and `GET` uses
the `query`, `variables`, `operationName`, and `extensions` URL parameters. An HTTP `200` response
containing both `data` and `errors` remains a successful transport response; GraphQL application
errors are response data.

`request set` updates native GraphQL fields independently with `--graphql-query`,
`--graphql-variables`, `--graphql-operation-name`, and `--graphql-extensions`; the query does not
need to be supplied again. Pass JSON `null` to clear variables, extensions, or the operation name;
for operation name, pass a JSON string (e.g. `"Viewer"`) to set it or JSON `null` to clear it.
`request create --type graphql` writes a native GraphQL item (`info.type: graphql`). GraphQL body
flags on create also imply that protocol. `request set` cannot convert between HTTP and GraphQL
protocols; recreate the request instead. OpenCollection 1.0.0
formally defines `query` and JSON-string `variables` in the
native GraphQL body. Probe also preserves `operationName` and `extensions` there as forward-compatible
GraphQL-over-HTTP fields; strict OpenCollection 1.0.0 schema validators may reject those two fields.

`request set` and `request create` also replace headers, query parameters, path
parameters, the HTTP body, and authentication. Pass JSON `null` to clear any of
those fields. An empty JSON array also clears a header or parameter list. Query
and path parameters are replaced independently, so changing one leaves the other
in place. Header and parameter objects require string `name` and `value`;
`disabled` is an optional boolean and defaults to false.

An HTTP body is a JSON object with `type` and `data`. The types are `json`,
`text`, `xml`, `sparql`, `form-urlencoded`, `multipart-form`, and `file`. Raw
types store `data` as a string. Form bodies store an array of `{name, value,
disabled}` fields. Multipart parts use `type` `text` or `file`, a string or
string-array `value`, and an optional `contentType`. Each file-body entry
requires `filePath`, `contentType`, and boolean `selected`. When the saved body is already a variant list, `--body` updates only the selected
variant's body and keeps every variant's title and selected flag. `--body null`
removes the whole body, including a variant list. Use `probe request variant` to
list, create, rename, duplicate, select, reorder, delete, or collapse HTTP and
native GraphQL body variants. Probe preserves unknown YAML properties on retained
variants and preserves unsupported siblings in the list. Probe rejects a
collapse that would discard an unsupported variant or a change that would
conflict with an unsupported selected variant.

`request variant list` also succeeds on imported requests with invalid variant
selections (empty list, none selected, or multiple selected), reporting
`validSelection: false` and `selectionIssue` (`empty`, `none_selected`, or
`multiple_selected`) so you can inspect and repair them. `request variant create`
is permitted on an `empty` variant list (creating and selecting the first variant);
`create`, `duplicate`, `delete`, and `collapse` refuse to mutate `none_selected`
or `multiple_selected` lists until they are repaired with `request variant select`.
When converting a single body to variants with `request variant create`, the
existing body is preserved as a named variant (`--existing-title`, defaulting to
the HTTP body type label or `Default` for GraphQL). Deleting the selected variant
selects an adjacent variant; deleting the last remaining variant is rejected—use
`request variant collapse` to convert back to a single body.

Invalid CLI arguments on `request variant`—such as empty or whitespace-only
`--title` / `--existing-title`, deleting the last remaining variant, or
wrong-protocol flags—return `invalid_arguments` (exit 2); out-of-bounds `--index`
values on `create` or `reorder` return `invalid_index` (exit 2). Persisted
variant-state or target-resolution failures—missing variants, `none_selected` /
`multiple_selected`, unknown or ambiguous `--variant` titles, and out-of-bounds
`--variant-index` targets—return `request_configuration` (exit 5) without
modifying the file.

`request run` accepts `--variant <title>` or `--variant-index <n>` (mutually
exclusive) to execute an HTTP or native GraphQL request with a specific body
variant without modifying the persisted selection. Both flags work with
`--dry-run` and are rejected for WebSocket requests (`invalid_arguments`, exit 2).
Missing/ambiguous titles, out-of-bounds `--variant-index`, and requests without
body variants return `request_configuration` (exit 5).

`request variant --json` documents return `schemaVersion`, `selector`, `type`,
`mode` (`none`, `single`, or `variants`), `validSelection`, `selectionIssue`,
`selectedIndex`, and `variants` (each entry containing `index`, `title`,
`selected`, and `body` for HTTP or `graphql` for GraphQL), plus `operation` on
mutating subcommands.

Authentication writes accept the JSON string `"inherit"`, or a JSON object for
`basic` (`username`, `password`), `bearer` (`token`), or `apikey` (`key`,
`value`, and `placement` of `header` or `query`). Other schemes, including
OAuth and AWS Signature, are rejected. Files that already store those schemes
still load, and edits that do not set `--auth` leave them unchanged. HTTP body
flags are rejected for a native GraphQL request.

Repeatable `--var <name=value>` arguments provide invocation-only variables for `request run`.
They override selected and inherited environment values before dependent variables are
interpolated, and also work without `--environment`. If a name is repeated, the last value
wins. Runtime variables are never written to the environment or collection source.

An enabled OpenCollection variable declared with `secret: true` has no value in the
collection file. For `request run --environment <name> --secret-provider env`, Probe
reads its effective logical name from the process environment. For example, a
declaration named `apiToken` reads the process variable `apiToken`; the request
continues to use `{{apiToken}}`. Inherited declarations and overrides follow the
normal environment rules. Enable this provider only for trusted collections: a
collection controls both the process-variable names it reads and the outbound
request destination. No `.env` file is loaded automatically. If a referenced
secret is missing, the run fails with `secret_variable_unavailable` before HTTP
execution. A backend failure is reported without its diagnostic content only if
the request uses that secret, directly or through another variable. Unused secret
declarations do not prevent an unrelated request from running.

The outbound request receives the runtime value. Request summaries, dry runs, and
JSON retain the `{{name}}` reference for secret fields. Exact occurrences of secret
values in the response reason, headers, and body are redacted, including byte sequences
in non-UTF-8 bodies. Failure messages for such a run withhold HTTP diagnostics; the error
category and exit code still reflect the failure kind. Encoded or otherwise
transformed echoes may remain visible in CLI output. When a runtime secret is used,
the reported final URL is the presentation request URL because redirects can encode
or transform secret text. The initial URL uses that safe presentation URL only when
URL, path, or query fields are secret-derived (including GraphQL GET parameters and
query API-key authentication), or a secret-derived native GraphQL method controls
whether fields enter the URL. A secret-derived ordinary HTTP method does not hide
the initial URL. Secret-derived API-key placement hides the initial URL for both
header and query placement; secret API-key names or values hide it only for query
placement. Secrets confined to headers, bodies, or other header authentication
values do not hide the effective initial URL. `--output <file>` intentionally saves the original server
response bytes; that file can contain echoed secrets and must be handled as sensitive.
A `--var name=value` override of a declared secret also stays secret, but process
environment injection is preferred: command-line
arguments may appear in shell history or process inspection. The CLI does not read
values stored in the operating-system credential store by the desktop application.

Use `-` instead of `<path>` to read a bundled OpenCollection YAML document from
stdin. Stdin does not represent an unbundled directory, and requests loaded this way
use bundled structural selectors.

`request set` is a deliberately small, non-interactive persistence command. At
least one supported request field is required. It updates the in-memory
request first, merges only those fields into the retained YAML document, and then
atomically replaces the source file. It is unavailable for stdin workspaces.
Human success output is a single line, such as `Updated request: items/0`.
`--json` still returns the complete updated request.

`request get` keeps top-level metadata, documentation, body/protocol summaries,
and authentication as detail lines. Headers, path parameters, and query parameters
have separate tables; enabled entries have a blank STATE and disabled entries show
`disabled`. The former `Headers:` heading is now the `Headers` section title,
path parameter names have no `:` prefix, and the former ` [disabled]` suffix is
now in STATE. Long header/parameter names and values truncate with an ellipsis
to fit the terminal; piped tables use a fixed 120-column limit. Scripts should use
`--json` for full values. Empty sections show `(none)` without an empty table. For example:

```text
Name: Get user
Selector: items/0
Type: http
Environment: local
Method: GET
URL: https://example.com/users/:id
Description: <unset>
Docs: <unset>
Headers
NAME     VALUE             STATE
Accept   application/json
X-Debug  true              disabled
Path parameters
NAME  VALUE  STATE
id    123
Query parameters
NAME   VALUE  STATE
limit  20
Body: <unset>
Authentication: <unset>
```

`collection get` reads collection `info.summary` and root `docs`. `collection set`
writes those fields only. OpenCollection collections have no `description` field,
and `--description` and `--description-json` are rejected. `folder get` reads one folder's `info.description`
and `docs`. `folder set` writes those fields only. Folder and collection
documentation accepts text via `--description` or `--docs`, or a JSON
string, `null`, or `{"content","type"}` object via `--description-json` or
`--docs-json`. An object is stored as `{content, type}` and is not flattened to
its content string. Explicit JSON `null` is stored as YAML null. `null` does not
remove the field. For folder and request descriptions, `--description <text>`
edits the content of an existing `{content, type}` value without changing its
type; an existing string remains a string, and an absent or null description
becomes a string. Use `--description-json` to replace the representation explicitly.

`collection unset`, `folder unset`, `request unset`, and `environment unset --description`
remove fields from the file. At least one field flag is required.
`--summary` and `--docs` on collection unset, `--description` and `--docs` on
folder and request unset, and `--description` on environment unset, take no value
and omit that key. They do not write YAML null. `set` remains set-only.

Request `info.description` uses the schema's `Description` type, which accepts the
same string, object, and null representations as collection/folder `Documentation`.
The [OpenCollection 1.0.0 schema](https://schema.opencollection.com/opencollection/v1.0.0.json)
defines HTTP and GraphQL request `docs` as a plain string, rather than `Documentation`.
`--docs <text>` writes that string; `request set --docs-json` is always rejected,
including for JSON strings. Objects and null are invalid request `docs` values;
use `request unset --docs` to remove the field. This distinction follows the schema.
`request list` and `folder list` omit description and docs. `request get`, `folder get`, and
`collection get` include them. Documentation writes are not applied by rename,
move, create, or other field updates unless that command is given the
documentation flag.

`environment set` and `environment unset` persist OpenCollection environment variables
and the environment `description` through the same repository path. `--environment`
names the environment to mutate; it does not resolve a request. One command writes
either a variable or a description. `set --name <var> --value <value>` writes a plain
variable on that environment, updating it when present or adding an override when the
value currently comes from a parent. `unset --name <var>` removes the variable entry
from that environment only, so a parent value can show through. Both variable commands
reject secrets, empty names, and stdin workspaces.

`set --description <text>` edits the environment description's content, retaining
an existing `{content, type}` representation and type. Otherwise it writes a string.
`set --description-json <json>` writes a JSON string, YAML null, or a `{content, type}`
object, using the same documentation value as folder and request descriptions. An
object is stored as `{content, type}` and is not flattened to its content string.
Explicit JSON `null` is stored as YAML null and does not remove the field.
`unset --description` takes no value and deletes the `description` key. It does not
write YAML null. `--description` and `--description-json` cannot be combined with
`--name` or `--value`. `unset --description-json` is rejected.

`environment delete` and `environment rename` use the same `--environment` flag for the
existing environment. `--name` on rename is the new identity, matching `environment create`.
Parent environments cannot be deleted or renamed; that failure is `environment_in_use`.
Stdin workspaces cannot be persisted.

Before committing, Probe compares the source file with the exact bytes that were
loaded. If another process changed it, the command fails with `workspace_modified`
instead of overwriting the external edit. Unknown YAML fields are retained, although
comments and original formatting may change when the YAML document is serialized.

Structural commands are non-interactive and use the same repository operation for bundled and
unbundled workspaces. Omit `--parent` for the collection root and omit `--index` to append.
`reorder` keeps an item in its current parent and requires its new zero-based `--index`.
Bundled selectors are structural and may change when siblings move. Unbundled creation and rename
derive lowercase hyphenated paths from names (requests use `.yml`); an existing destination is
never overwritten.

Bundled edits atomically replace the single collection document. Unbundled ordering is persisted
as `info.seq` in each affected sibling document. Multi-file ordering writes retain rollback
snapshots, and file/directory moves are rolled back if metadata persistence fails. Every retained
source is compared byte-for-byte before a structural write, so external changes fail safely.
Durable recovery directories with manifests are retained if a multi-document rollback cannot
complete.

`--quiet` (or `-q`) suppresses stdout for successful commands, which is useful when
only the exit status matters. Failure diagnostics remain on stderr. `--quiet` and
`--json` are mutually exclusive because structured mode always emits a result.

## Request Selectors

Selectors are repository locators, not session-only `RequestKey` values:

- Unbundled collection: workspace-relative YAML path, such as
  `users/list-users.yml`.
- Bundled collection: structural source path, such as `items/0/items/2`.

Use `request list` to discover valid selectors. Request names are never treated as
identity.

## JSON Output

`collection validate --json` returns:

```json
{
  "schemaVersion": 1,
  "collection": {
    "name": "Example",
    "summary": null,
    "version": null
  },
  "counts": {
    "environments": 0,
    "folders": 1,
    "requests": 2
  },
  "valid": true,
  "warnings": []
}
```

Validation succeeds when a valid collection contains future item, body, or parameter
types or unsupported authentication fields. `warnings` identifies each retained YAML
location with a structural `path`, a stable `code`, and the unsupported `value`.
Authentication warnings can describe values retained in the projected request but
ignored by Probe's HTTP execution engine.
The human output lists up to 20 warnings and the total count. Unknown source values
remain in the YAML when supported fields are edited and saved.

Every JSON success and error document has top-level `schemaVersion: 1`. Fields may be
added compatibly within schema version 1, but documented fields will not be removed or
change type without incrementing the version.

`collection create --json` returns:

```json
{
  "schemaVersion": 1,
  "collection": {
    "name": "pets"
  },
  "counts": {
    "environments": 0,
    "folders": 0,
    "requests": 0
  },
  "created": true,
  "path": "/tmp/pets.yml"
}
```

`collection import yaak --json` returns:

```json
{
  "schemaVersion": 1,
  "counts": { "environments": 1, "folders": 1, "requests": 1 },
  "defaultEnvironment": "Global Variables",
  "imported": true,
  "partial": false,
  "path": "/tmp/imported.yml",
  "sourceFormat": "yaak_export",
  "projectionWarnings": [],
  "warnings": [],
  "workspace": { "id": "wk_1", "name": "Pets" }
}
```

`collection import postman --json` returns:

```json
{
  "schemaVersion": 1,
  "collection": { "id": "8dcb...", "name": "Pets" },
  "collectionVariablesEnvironment": "Postman Collection Variables",
  "counts": { "environments": 1, "folders": 1, "requests": 2 },
  "imported": true,
  "partial": false,
  "path": "/tmp/imported.yml",
  "sourceFormat": "postman_collection_v2_1",
  "projectionWarnings": [],
  "warnings": []
}
```

`collection.id`, `collection.name`, `collectionVariablesEnvironment`, and `defaultEnvironment` are nullable.
Postman v2.0 uses `postman_collection_v2_0` as `sourceFormat`.
`projectionWarnings` uses the same `{path, code, value}` shape as validation
warnings for values preserved in the created OpenCollection file but unsupported
by Probe's runtime.

`request list --json` returns a `requests` array. Each entry has nullable `method`,
`name`, and `url` fields plus a string `selector` and a `type` field (`http` or `graphql`).
List entries omit `description` and `docs`.

`folder list --json` returns a `folders` array in deterministic collection order.
Each entry has nullable `name` and `parent` fields plus a string `selector`.
List entries omit `description` and `docs`.

`collection get --json` returns `collection.name`, `collection.summary`, and
`collection.docs`. `folder get --json` returns `name`, `selector`, `description`,
and `docs`. Documentation JSON is a string, `null`, or an object
`{"content","type"}`. `null` covers both an omitted field and explicit null.
`collection set --json` and `folder set --json` return the same objects after the
write, with `"updated": true`. `collection unset --json` returns `operation` and
`fields`. `folder unset --json` and `request unset --json` also return
`selector`. `fields` lists the removed names in command order: `summary`,
`description`, then `docs`.

`request get --json` returns `authentication`, `body`, `description`, `docs`, `environment`, `graphql`, `headers`,
`method`, `name`, `pathParameters`, `queryParameters`, `selector`, and `url`. `description`
is a documentation value. `docs` is a string or `null`. `environment` is the
selected name or JSON `null`. Missing optional values are JSON `null`. Headers and
query and path parameters contain stable `disabled`, `name`, and `value` fields. Path
parameters are referenced from URLs with `:variableName` segments.

The additional `type` field is `http` or `graphql`. `graphql` is JSON `null` for HTTP requests.
For native GraphQL requests it contains nullable `query`, `variables`, `operationName`, and
`extensions` fields for the selected body. GraphQL body variants must have exactly one selected
entry for inspection, editing, or execution.

`request set --json` returns the same request shape after the persisted update,
with `environment` set to JSON `null`.

`request variables --json` returns variables sorted by name, with deduplicated usages in
request-field order:

```json
{
  "schemaVersion": 1,
  "variables": [
    {
      "name": "token",
      "defined": true,
      "secret": true,
      "usages": [
        { "location": "header", "name": "Authorization" },
        { "location": "authentication", "name": "token" }
      ]
    }
  ]
}
```

Without `--environment`, `defined` and `secret` are false because no effective
environment was selected. Usage locations are `method`, `url`, `header`,
`query_parameter`, `path_parameter`, `body`, `graphql_query`, `graphql_variables`,
`graphql_operation_name`, `graphql_extensions`, `form_urlencoded`, `multipart`, `file`,
or `authentication`. Named request fields also include `name`.

`environment list` prints `NAME` and `EXTENDS` as aligned human-readable columns.
`environment list --json` returns an `environments` array. Each entry has `name`,
nullable `extends`, and `description` when the environment has one. `description` is
a string, `null` for an explicit YAML null, or a `{"content","type"}` object. An
environment with no description omits `description` instead of returning JSON null.

`environment set --json` and `environment unset --json` for a variable return
`environment`, `name`, and `operation`. `set` also returns `value`. A description
`set` returns `environment`, `operation`, and `description`. `unset --description`
returns `environment`, `operation`, and `fields` containing `description`.

`environment create --json` returns `environment` and `operation`, plus `extends` when a
parent was supplied. `environment delete --json` returns `environment` and `operation`.
`environment rename --json` returns `environment` (the new name), `previousEnvironment`,
and `operation`.

Structural commands return stable fields `operation`, `itemType`, `previousSelector`, `selector`,
`parent`, `index`, and `selectorRemaps`. The remap object contains every surviving known
repository selector, including siblings whose bundled structural selector shifted. `selector`
and `index` are `null` after deletion; `previousSelector` is `null` after creation.

`request run --json` returns:

```json
{
  "schemaVersion": 1,
  "request": {
    "type": "http",
    "graphql": null,
    "method": "GET",
    "url": "https://api.example.com/users"
  },
  "response": {
    "body": {
      "content": "{\"users\":[]}",
      "encoding": "utf8",
      "omissionReason": null,
      "omitted": false,
      "outputPath": null
    },
    "durationMs": 128,
    "headers": [
      { "name": "content-type", "value": "application/json" }
    ],
    "reason": "OK",
    "sizeBytes": 12,
    "status": 200,
    "url": "https://api.example.com/users"
  }
}
```

UTF-8 bodies up to 16 MiB are included directly. Larger and binary bodies are omitted
from stdout with `omitted: true`; rerun with `--output <file>` to retain them. When an
output file is used, `outputPath` identifies it and `content` remains `null`.

`request run --dry-run --json` returns the resolved request without executing it:

```json
{
  "schemaVersion": 1,
  "dryRun": true,
  "request": {
    "type": "http",
    "graphql": null,
    "method": "GET",
    "url": "https://api.example.com/users"
  }
}
```

The `request` object matches a live `request run --json` document. There is no
`response` field because no HTTP request is sent.

When collection or CLI assertions are present and all active checks pass,
`request run --json` also includes an `assertions` array:

```json
{
  "schemaVersion": 1,
  "request": {
    "type": "http",
    "graphql": null,
    "method": "GET",
    "url": "https://api.example.com/users"
  },
  "response": {
    "body": {
      "content": "{\"users\":[]}",
      "encoding": "utf8",
      "omissionReason": null,
      "omitted": false,
      "outputPath": null
    },
    "durationMs": 128,
    "headers": [
      { "name": "content-type", "value": "application/json" }
    ],
    "reason": "OK",
    "sizeBytes": 12,
    "status": 200,
    "url": "https://api.example.com/users"
  },
  "assertions": [
    { "source": "collection", "index": 0, "outcome": "passed", "actual": "200", "actualTruncated": false },
    { "source": "cli", "index": 0, "outcome": "passed", "actual": "0", "actualTruncated": false }
  ]
}
```

An error outcome adds `"error": {"category": "body_unavailable"}` or another
value-free evaluator category: `unsupported_expression`, `unsupported_operator`,
`missing_expected_value`, `variable_resolution`, `invalid_expected_value`,
`invalid_json_body`, `missing_property`, or `incompatible_operands`.
Passed and failed checks add `actual` (redacted display text) and
`actualTruncated` (boolean). Errors and disabled checks omit both fields. Actuals
use the same unified secret redactor as response presentation, including secrets
resolved by later assertions. Strings are decoded before redaction; numbers use
JSON spelling. Structured values are JSON display text and may be fully redacted.
After redaction, values longer than 512 Unicode characters end with
`… [truncated]` and set `actualTruncated: true`. Human failure diagnostics follow
the counts line with each failed or errored assertion, identified by source and
1-based index. Each shows its original expression, operator, and expected value,
with secrets redacted (including decoded literal secrets). Unsupported expressions
and operators, and literals that cannot be checked safely after decoding, use
`[REDACTED]`. Unary operators omit their ignored expected value. The complete
check is capped after redaction at 1024 Unicode characters, followed by
`… [truncated]`, independently of the actual-value limit.
Failed checks show the already redacted actual display text, including truncation
markers; errored checks show
the shared value-free diagnostic. Successful human output separates the response
body and assertion summary with one blank line. Quiet stderr and JSON error
messages retain the single counts line. Existing JSON fields, exit codes, flags,
outcome names, and error categories are unchanged. `BodyUnavailable` still emits
the `body_unavailable` category.
Descriptions remain absent from CLI result diagnostics. Expressions and expected
values are included only in human failure diagnostics.

Structured errors use:

```json
{
  "schemaVersion": 1,
  "error": {
    "category": "request_not_found",
    "exitCode": 4,
    "message": "request selector not found: missing.yml"
  }
}
```

`error.category` and `error.exitCode` are the stable programmatic failure contract.
`error.message` is a human diagnostic and may include platform-specific paths or I/O
text, so automation must not parse it. JSON stdout never contains progress output,
terminal escape sequences, or logs.

Environment failures use exit code 5 and stable categories including
`environment_not_found`, `duplicate_environment`, `environment_in_use`,
`missing_variable`, `variable_not_found`,
`secret_variable_unavailable`, and
`environment_resolution`. Secret variables declared by OpenCollection do not contain
their values; a referenced secret with no invocation override or selected runtime
provider value reports `secret_variable_unavailable` rather than silently substituting
an empty value.

HTTP request configuration errors use exit code 5 and category
`request_configuration`. Timeout, cancellation, connection, protocol, and response
body failures use exit code 6 with categories such as `request_timeout`,
`request_cancelled`, and `network_execution`. Output-file failures use `output_error`.
Failure to read a stdin workspace uses `stdin_error` and exit code 3; invalid YAML read
from stdin uses `invalid_workspace` and exit code 3.

Persistence failures use exit code 7. Stable categories are `workspace_modified` for
external-modification conflicts, `persistence_read_only` for stdin sources,
`recovery_required` when a multi-file rollback could not be completed, and
`committed_refresh_failed` when persistence succeeded but the workspace could not be refreshed.
`committed_cleanup_failed` means deletion committed but an out-of-workspace tombstone requires
manual cleanup. Callers must not retry operations reported as committed failures without
reloading the workspace. Other serialization or filesystem failures use `persistence_error`.

Structural validation uses stable categories `folder_not_found`, `destination_not_found`,
`duplicate_destination`, `invalid_destination`, `invalid_name`, and `invalid_index`.
Missing request/folder selectors use exit code 4; invalid destinations, names, duplicates, and
indices use exit code 2.

Postman and Yaak compatibility failures use exit code 8 and category
`unsupported_import`. Malformed or unsupported import schemas use `invalid_import` and
exit code 3; a missing or ambiguous Yaak workspace selection, invalid provider-specific
arguments, and an existing destination use exit code 2. Other destination write
failures use the existing persistence categories and exit code 7.

A completed `request run` with a failed or errored assertion uses exit code 9 and
category `assertion_failed`. Malformed `--assert` syntax, `--expect` migration errors,
and combining `--assert` with `--dry-run` or WebSocket use `invalid_arguments` and
exit code 2.

`collection validate` requires the OpenCollection `1.0.0` marker, explicit collection
metadata, and a `bundled` flag matching whether the source is a bundled file/stdin document or
an unbundled directory. Duplicate environments and invalid inheritance graphs are rejected.

## Exit Codes

| Code | Category |
| ---: | --- |
| 0 | Success |
| 2 | Invalid arguments |
| 3 | Invalid workspace or parse failure |
| 4 | Request or folder not found |
| 5 | Configuration or environment error |
| 6 | Network, cancellation, execution, or response-output error |
| 7 | Persistence failure or external-modification conflict |
| 8 | Import compatibility failure |
| 9 | Assertion failure or evaluation error |
