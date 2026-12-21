//! Command-line presentation adapter for Probe.

#![forbid(unsafe_code)]

use std::io::{self, Read, Write};

use probe_application::imports::ImportSource;
use serde_json::json;

mod agent;
mod collection;
mod command;
mod curl;
mod environment;
mod error;
mod presentation;
mod request;
mod request_input;
mod streaming;
mod structure;
mod variant;
mod workspace;

use command::{Command, parse as parse_command};
use error::CliError;
use workspace::{WorkspaceInput, load};

/// Exit code used when command-line arguments are invalid.
pub const INVALID_ARGUMENTS_EXIT_CODE: u8 = 2;
/// Exit code used when a workspace cannot be loaded or parsed.
pub const INVALID_WORKSPACE_EXIT_CODE: u8 = 3;
/// Exit code used when a request selector does not exist.
pub const REQUEST_NOT_FOUND_EXIT_CODE: u8 = 4;
/// Exit code reserved for environment and configuration errors.
pub const CONFIGURATION_EXIT_CODE: u8 = 5;
/// Exit code used for request execution and output errors.
pub const EXECUTION_EXIT_CODE: u8 = 6;
/// Exit code used for persistence failures and external-modification conflicts.
pub const PERSISTENCE_EXIT_CODE: u8 = 7;
/// Exit code used when a source requires an explicitly lossy import.
pub const IMPORT_EXIT_CODE: u8 = 8;
/// Exit code used when a completed response fails a collection or CLI assertion.
pub const ASSERTION_EXIT_CODE: u8 = 9;
/// Version of the documented machine-readable JSON contracts.
pub const JSON_SCHEMA_VERSION: u64 = 1;

/// Captured CLI output and process status.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RunOutput {
    /// Command output written to stdout.
    pub stdout: String,
    /// Diagnostics written to stderr.
    pub stderr: String,
    /// Process exit code.
    pub exit_code: u8,
}

impl RunOutput {
    fn success(stdout: String) -> Self {
        Self {
            stdout,
            stderr: String::new(),
            exit_code: 0,
        }
    }

    fn failure(error: CliError, json_output: bool) -> Self {
        if json_output {
            let mut value = json!({
                "schemaVersion": JSON_SCHEMA_VERSION,
                "error": {
                    "category": error.category,
                    "exitCode": error.exit_code,
                    "message": error.message,
                }
            });
            if let Some(details) = error.details {
                value["error"]["details"] = details;
            }
            Self {
                stdout: pretty_json(&value),
                stderr: String::new(),
                exit_code: error.exit_code,
            }
        } else {
            Self {
                stdout: String::new(),
                stderr: format!("error[{}]: {}\n", error.category, error.message),
                exit_code: error.exit_code,
            }
        }
    }
}

#[derive(Debug)]
struct CommandOutput {
    human: String,
    json: serde_json::Value,
}

impl CommandOutput {
    fn render(self, json_output: bool, quiet: bool) -> String {
        if quiet {
            String::new()
        } else if json_output {
            pretty_json(&versioned_json(self.json))
        } else {
            self.human
        }
    }
}

/// Returns the stable top-level help text.
#[must_use]
pub const fn help() -> &'static str {
    concat!(
        "Probe - a fast, native, local-first API client\n",
        "\n",
        "Usage: probe [OPTIONS] <COMMAND>\n",
        "\n",
        "Commands:\n",
        "  agent skill install [--force]            Install the bundled Probe agent skill\n",
        "  collection create <path>            Create an empty bundled collection\n",
        "  collection import postman <source> <destination>  Import a Postman collection\n",
        "  collection import yaak <source> <destination>     Import a Yaak workspace\n",
        "  collection validate <path>          Validate an OpenCollection workspace\n",
        "  collection get <path>               Show collection summary and docs\n",
        "  collection set <path>               Set collection summary or docs\n",
        "  collection unset <path>             Remove collection summary or docs\n",
        "  request list <path>                 List requests\n",
        "  request get <path> <selector>       Inspect a request\n",
        "  request variables <path> <selector> Discover variables referenced by a request\n",
        "  request run <path> <selector>       Execute a request\n",
        "  request set <path> <selector>       Set and persist request fields, description, or docs\n",
        "  request unset <path> <selector>     Remove request description or docs\n",
        "  request import curl <workspace> --name <name>  Import cURL from stdin or --file\n",
        "  request variant <subcommand>        Manage HTTP and GraphQL body variants\n",
        "  request create|rename|delete|move|reorder   Edit request structure\n",
        "  folder list <path>                  List folders\n",
        "  folder get <path> <selector>        Show one folder's description and docs\n",
        "  folder set <path> <selector>        Set folder description or docs\n",
        "  folder unset <path> <selector>      Remove folder description or docs\n",
        "  folder create|rename|delete|move|reorder    Edit folder structure\n",
        "  environment create <path>           Create a new environment\n",
        "  environment list <path>             List environments\n",
        "  environment set <path>              Set an environment variable or description\n",
        "  environment unset <path>            Remove an environment variable or description\n",
        "  environment delete <path>           Delete an environment\n",
        "  environment rename <path>           Rename an environment\n",
        "\n",
        "cURL import requires piped/redirected stdin or --file; interactive stdin is rejected.\n",
        "cURL import saves literal secrets in plaintext OpenCollection YAML; it never executes the request.\n",
        "\n",
        "Options:\n",
        "      --environment <name>  Environment used to resolve or mutate variables\n",
        "      --extends <name>       Parent environment for environment create\n",
        "      --output <file>        Write an HTTP/GraphQL response body to a file\n",
        "      --send <text>          Send literal WebSocket text; may be repeated\n",
        "      --send-binary <BASE64> Decode standard Base64 and send binary; repeatable\n",
        "      --stdin-format <text|binary>  WebSocket stdin lines: text (default)\n",
        "                                  or each Base64 line -> binary\n",
        "      --max-messages <n>     Close after n inbound WebSocket messages\n",
        "      --timeout <seconds>    Bound a live WebSocket run (positive integer)\n",
        "      --show-headers         Include HTTP/GraphQL response headers in human output\n",
        "      --var <NAME=VALUE>     Override a variable for this request execution; may be repeated\n",
        "      --variant <title>      Select a body variant by exact title\n",
        "      --variant-index <n>    Select a body variant by zero-based index\n",
        "      --title <title>        Set a body variant title\n",
        "      --existing-title <title>  Title for the preserved single body when creating the first variant\n",
        "      --select               Select the created or duplicated body variant\n",
        "      --secret-provider env  Resolve declared secrets from process environment\n",
        "      --strict-variables      Reject request variables without an available value\n",
        "      --dry-run               Resolve a request without sending it\n",
        "      --assert <expr>         Assert HTTP/GraphQL response; may be repeated\n",
        "      --no-assertions         Skip collection assertions; keep explicit --assert checks\n",
        "      --name <name>          Set a request, folder, collection, environment, or variable name\n",
        "      --summary <text>       Set a collection summary\n",
        "      --description <text>   Edit description content; preserve existing type\n",
        "      --description-json <json>  Set description as a JSON string, null, or {content,type} object\n",
        "      --docs <text>          Set documentation as a string\n",
        "      --docs-json <json>     Set collection or folder docs as JSON; invalid for request docs\n",
        "      --file <path>          Read a cURL command from a file instead of stdin\n",
        "      --method <method>      Set an HTTP method\n",
        "      --url <url>            Set a request URL\n",
        "      --type <http|graphql>  Request protocol for request create\n",
        "      --headers <json>       Replace headers with a JSON array, or null to clear\n",
        "      --query-parameters <json> Replace query parameters with a JSON array, or null to clear\n",
        "      --path-parameters <json> Replace path parameters with a JSON array, or null to clear\n",
        "      --body <json>          Set an HTTP body object, or null to clear\n",
        "      --auth <json>          Set authentication as a JSON object or string, or null to clear\n",
        "      --graphql-query <text> Set a GraphQL query document\n",
        "      --graphql-variables <json> Set GraphQL variables as a JSON object or null\n",
        "      --graphql-operation-name <name> Set a GraphQL operation name, or null to clear\n",
        "      --graphql-extensions <json> Set GraphQL extensions as a JSON object or null\n",
        "      --value <value>        Set an environment variable value\n",
        "      --parent <selector>    Destination folder (omit for collection root)\n",
        "      --index <index>        Zero-based insertion position (omit to append)\n",
        "      --workspace <id>       Select a workspace from a multi-workspace import\n",
        "      --allow-partial        Explicitly allow lossy import conversion\n",
        "      --force               Replace existing Probe agent skill files\n",
        "      --json                Emit versioned JSON (live WebSocket: NDJSON)\n",
        "  -q, --quiet               Suppress successful command output\n",
        "  -h, --help                Print help\n",
        "  -V, --version             Print version\n",
    )
}

/// Returns the probe CLI version, sourced from the Cargo workspace version.
#[must_use]
pub const fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

const AGENT_HELP: &str = concat!(
    "Usage: probe agent <COMMAND>\n",
    "\n",
    "Commands:\n",
    "  skill install [--force] [--json]  Install the bundled skill in ~/.agents/skills/probe\n",
    "\n",
    "Identical files are left unchanged. Use --force to update differing files.\n",
);

const COLLECTION_HELP: &str = concat!(
    "Usage: probe collection <COMMAND>\n",
    "\n",
    "Commands:\n",
    "  create <path> [--name <name>]  Create an empty bundled OpenCollection YAML file\n",
    "  import postman <source.json> <destination> [--allow-partial]\n",
    "  import yaak <source> <destination> [--workspace <id>] [--allow-partial]\n",
    "  validate <path|->              Validate a bundled file, stdin (-), or unbundled directory\n",
    "  get <path|->                   Show collection name, summary, and docs\n",
    "  set <path> [--summary <text>] [--docs <text>] [--docs-json <json>]\n",
    "  unset <path> [--summary] [--docs]  Remove summary and/or docs from the file\n",
    "\n",
    "create writes a new bundled collection and refuses to overwrite an existing path.\n",
    "When --name is omitted, the collection title is the file stem. A missing .yml\n",
    "extension is added. validate accepts a bundled YAML file, stdin (-), or an unbundled directory.\n",
    "Postman import accepts an official Collection v2.0 or v2.1 JSON export. Yaak import\n",
    "accepts an official export JSON file or Directory Sync folder. Imports never\n",
    "overwrites an existing destination. Multi-workspace exports require --workspace.\n",
);

const REQUEST_HELP: &str = concat!(
    "Usage: probe request <COMMAND>\n",
    "\n",
    "Commands:\n",
    "  list <path|->                 List requests and repository selectors\n",
    "  get <path|-> <selector> [--environment <name>] [--strict-variables]  Inspect one request\n",
    "  variables <path|-> <selector> [--environment <name>]  Discover referenced variables\n",
    "  run <path|-> <selector> [--environment <name>] [--strict-variables] [--var <NAME=VALUE>]... [--variant <title> | --variant-index <n>] [--secret-provider env] [--output <file>] [--show-headers] [--dry-run] [--assert <expr>]... [--no-assertions] [--send <text>]... [--send-binary <BASE64>]... [--stdin-format <text|binary>] [--max-messages <n>] [--timeout <seconds>]\n",
    "  set <path> <selector> [--name <name>] [--method <method>] [--url <url>] [--description <text>] [--description-json <json>] [--docs <text>] [--headers <json-or-null>] [--query-parameters <json-or-null>] [--path-parameters <json-or-null>] [--body <json-or-null>] [--auth <json-or-null>] [--graphql-query <text>] [--graphql-variables <json-or-null>] [--graphql-operation-name <json-string-or-null>] [--graphql-extensions <json-or-null>]\n",
    "  unset <path> <selector> [--description] [--docs]  Remove description and/or docs from the file\n",
    "  create <path> --name <name> [--parent <folder>] [--index <index>] [--method <method>] [--url <url>] [--type http|graphql] [--headers <json-or-null>] [--query-parameters <json-or-null>] [--path-parameters <json-or-null>] [--body <json-or-null>] [--auth <json-or-null>] [--graphql-query <text>] [--graphql-variables <json-or-null>] [--graphql-operation-name <json-string-or-null>] [--graphql-extensions <json-or-null>]\n",
    "  import curl <workspace> --name <name> [--parent <folder>] [--index <index>] [--file <path>] [--json]\n",
    "  variant list <path|-> <selector> [--json]\n",
    "  variant create <path> <selector> --title <title> [--body <json>] [--graphql-query <text>] [--graphql-variables <json-or-null>] [--graphql-operation-name <json-string-or-null>] [--graphql-extensions <json-object-or-null>] [--existing-title <title>] [--index <index>] [--select] [--json]\n",
    "  variant rename <path> <selector> (--variant <title> | --variant-index <n>) --title <new-title> [--json]\n",
    "  variant duplicate <path> <selector> (--variant <title> | --variant-index <n>) [--title <new-title>] [--select] [--json]\n",
    "  variant select <path> <selector> (--variant <title> | --variant-index <n>) [--json]\n",
    "  variant reorder <path> <selector> (--variant <title> | --variant-index <n>) --index <index> [--json]\n",
    "  variant delete <path> <selector> (--variant <title> | --variant-index <n>) [--json]\n",
    "  variant collapse <path> <selector> [--variant <title> | --variant-index <n>] [--json]\n",
    "  rename <path> <selector> --name <name>\n",
    "  delete <path> <selector>\n",
    "  move <path> <selector> [--parent <folder>] [--index <index>]\n",
    "  reorder <path> <selector> --index <index>\n",
    "\n",
    "Options:\n",
    "      --var <NAME=VALUE>  Override a variable for this request execution. May be specified multiple times.\n",
    "      --secret-provider env  Resolve declared secrets from process environment.\n",
    "      --strict-variables   Reject request variables without an available value.\n",
    "      --dry-run            Resolve the request without opening a connection.\n",
    "      --assert <expr>      HTTP/GraphQL only: EXPRESSION OPERATOR [VALUE]; repeat for AND checks.\n",
    "      --no-assertions      Skip persisted collection assertions; keep --assert checks.\n",
    "      --send <text>        WebSocket only: send literal text; repeatable.\n",
    "      --send-binary <BASE64>  WebSocket only: standard Base64 -> binary;\n",
    "                            repeatable, in argument order.\n",
    "      --stdin-format <text|binary>  WebSocket stdin: text (default)\n",
    "                                  or each Base64 line -> binary.\n",
    "      --max-messages <n>   WebSocket only: close after n inbound messages.\n",
    "      --timeout <seconds>  WebSocket only: CLI live-run bound, not connection timeout.\n",
    "\n",
    "cURL import rejects interactive stdin; pipe/redirect a cURL command or use --file <path>.\n",
    "cURL import reads stdin or --file and never executes the request. Literal authorization\n",
    "headers, cookies, credentials, and bodies may be saved in plaintext OpenCollection YAML.\n",
    "\n",
    "WebSocket runs stream interactively: > outbound, < inbound. --json emits NDJSON.\n",
    "--output, --show-headers and --assert apply only to HTTP/GraphQL runs.\n",
    "Live HTTP/GraphQL runs evaluate collection assertions automatically.\n",
    "Operators: equals, notEquals, contains, notContains, greaterThan, lessThan, isNull, isNotNull.\n",
    "--assert is incompatible with --dry-run. Assertion failures/errors exit 9.\n",
    "Breaking change from v1.1.1: --expect removed; use --assert 'response.status equals 200'.\n",
);

const FOLDER_HELP: &str = concat!(
    "Usage: probe folder <COMMAND>\n",
    "\n",
    "Commands:\n",
    "  list <path|->                 List folders and repository selectors\n",
    "  get <path|-> <selector>       Show one folder's description and docs\n",
    "  set <path> <selector> [--description <text>] [--description-json <json>] [--docs <text>] [--docs-json <json>]\n",
    "  unset <path> <selector> [--description] [--docs]  Remove description and/or docs from the file\n",
    "  create <path> --name <name> [--parent <folder>] [--index <index>]\n",
    "  rename <path> <selector> --name <name>\n",
    "  delete <path> <selector>\n",
    "  move <path> <selector> [--parent <folder>] [--index <index>]\n",
    "  reorder <path> <selector> --index <index>\n",
);

const ENVIRONMENT_HELP: &str = concat!(
    "Usage: probe environment <COMMAND>\n",
    "\n",
    "Commands:\n",
    "  list <path|->                 List environments\n",
    "  create <path> --name <name> [--extends <parent>]\n",
    "  set <path> --environment <name> (--name <var> --value <value> | --description <text> | --description-json <json>)\n",
    "  unset <path> --environment <name> (--name <var> | --description)\n",
    "  delete <path> --environment <name>\n",
    "  rename <path> --environment <name> --name <new>\n",
    "\n",
    "List prints each environment's name and parent. JSON entries include description\n",
    "when the environment has one and omit that field when it is absent. Create adds a new\n",
    "environment with an optional parent. Delete removes a leaf environment.\n",
    "Rename changes a leaf environment's name. Set writes a plain variable on the named\n",
    "environment, or sets its description. A parent-only variable is overridden on the\n",
    "selected environment. Unset removes that environment's variable entry so a parent\n",
    "value can show through, or removes the description key. Description unset does not\n",
    "write null. Stdin workspaces cannot be persisted.\n",
);

/// Runs the CLI adapter for arguments that exclude the executable name.
#[must_use]
pub fn run<I, S>(args: I) -> RunOutput
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    run_with_stdin(args, &mut io::empty())
}

/// Captures CLI output using a finite reader for workspace YAML and WebSocket lines.
/// Live interactive callers should use [`run_with_io`] with a bounded input channel.
#[must_use]
pub fn run_with_stdin<I, S, R>(args: I, stdin: &mut R) -> RunOutput
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
    R: Read,
{
    let mut stdout = Vec::new();
    let mut stderr = Vec::new();
    let code = run_with_io(args, stdin, &mut stdout, &mut stderr, |reader| {
        // Legacy capture helpers accept finite readers. Live callers inject a
        // bounded input channel instead, without blocking the event consumer.
        let mut text = String::new();
        reader.read_to_string(&mut text)?;
        let lines = text
            .split_inclusive('\n')
            .map(|line| Ok(streaming::strip_terminator(line.to_owned())))
            .collect::<Vec<_>>();
        let (tx, rx) = tokio::sync::mpsc::channel(16);
        std::thread::spawn(move || {
            for line in lines {
                if tx.blocking_send(line).is_err() {
                    break;
                }
            }
        });
        Ok(rx)
    })
    .expect("writing to capture buffers cannot fail");
    RunOutput {
        stdout: String::from_utf8(stdout).expect("CLI output is UTF-8"),
        stderr: String::from_utf8(stderr).expect("CLI diagnostics are UTF-8"),
        exit_code: code,
    }
}

/// Runs commands with injectable writers and a lazy, bounded interactive input
/// channel. The input factory is called only after a live WebSocket connects,
/// after any workspace YAML has been consumed. Lines must omit their terminator.
/// EOF is represented by dropping the input sender; it does not close the session.
pub fn run_with_io<I, S, R, F>(
    args: I,
    stdin: &mut R,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
    input: F,
) -> io::Result<u8>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
    R: Read,
    F: FnMut(&mut dyn Read) -> io::Result<tokio::sync::mpsc::Receiver<io::Result<String>>>,
{
    run_with_io_and_terminal(args, stdin, false, stdout, stderr, input)
}

/// Runs commands with an explicit terminal status for the supplied reader.
/// The executable detects this at its stdin boundary; injected readers default to
/// non-terminal in [`run_with_io`]. Terminal stdin requires `--file` for cURL import.
/// Other commands retain the same input and streaming behavior as [`run_with_io`].
pub fn run_with_io_and_terminal<I, S, R, F>(
    args: I,
    stdin: &mut R,
    stdin_is_terminal: bool,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
    mut input: F,
) -> io::Result<u8>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
    R: Read,
    F: FnMut(&mut dyn Read) -> io::Result<tokio::sync::mpsc::Receiver<io::Result<String>>>,
{
    let mut live = streaming::LiveOutput::new(stdout, stderr, &mut input);
    let output = run_internal(args, stdin, stdin_is_terminal, &mut live);
    live.stdout.write_all(output.stdout.as_bytes())?;
    live.stderr.write_all(output.stderr.as_bytes())?;
    live.stdout.flush()?;
    live.stderr.flush()?;
    Ok(output.exit_code)
}

fn run_internal<I, S, R>(
    args: I,
    stdin: &mut R,
    stdin_is_terminal: bool,
    live: &mut streaming::LiveOutput<'_>,
) -> RunOutput
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
    R: Read,
{
    let mut args: Vec<String> = args
        .into_iter()
        .map(|argument| argument.as_ref().to_owned())
        .collect();
    let json_count = remove_flags(&mut args, &["--json"]);
    let json_output = json_count == 1;
    let quiet_count = remove_flags(&mut args, &["-q", "--quiet"]);
    let quiet = quiet_count == 1;

    if json_count > 1 {
        return RunOutput::failure(
            CliError::invalid_arguments("--json may only be specified once"),
            true,
        );
    }
    if quiet_count > 1 {
        return RunOutput::failure(
            CliError::invalid_arguments("--quiet may only be specified once"),
            json_output,
        );
    }
    if json_output && quiet {
        return RunOutput::failure(
            CliError::invalid_arguments("--json and --quiet cannot be used together"),
            true,
        );
    }

    if args.is_empty() || args == ["-h"] || args == ["--help"] {
        return RunOutput::success(help().to_owned());
    }
    if contains_help(&args) {
        let help = match args.first().map(String::as_str) {
            Some("agent") => AGENT_HELP,
            Some("collection") => COLLECTION_HELP,
            Some("request") => REQUEST_HELP,
            Some("folder") => FOLDER_HELP,
            Some("environment") => ENVIRONMENT_HELP,
            _ => help(),
        };
        return RunOutput::success(help.to_owned());
    }
    if args == ["-V"] || args == ["--version"] {
        let output = CommandOutput {
            human: format!("probe {}\n", version()),
            json: json!({
                "name": "probe",
                "version": version()
            }),
        };
        return RunOutput::success(output.render(json_output, quiet));
    }

    live.mode = streaming::OutputMode::from_flags(json_output, quiet);
    match parse_command(args).and_then(|command| {
        if stdin_is_terminal && matches!(&command, Command::ImportCurl { file: None, .. }) {
            return Err(CliError::invalid_arguments(
                "cURL import requires piped or redirected stdin; pipe a cURL command into probe request import curl or use --file <path>",
            ));
        }
        execute(command, stdin, live)
    }) {
        Ok(_) if live.started => RunOutput {
            stdout: String::new(),
            stderr: String::new(),
            exit_code: live.exit_code,
        },
        Ok(output) => RunOutput::success(output.render(json_output, quiet)),
        Err(error) => RunOutput::failure(error, json_output),
    }
}

fn contains_help(args: &[String]) -> bool {
    let mut literal = false;
    for argument in args {
        if literal {
            literal = false;
            continue;
        }
        if matches!(argument.as_str(), "--send" | "--send-binary") {
            literal = true;
        } else if matches!(argument.as_str(), "-h" | "--help") {
            return true;
        }
    }
    false
}

fn remove_flags(args: &mut Vec<String>, flags: &[&str]) -> usize {
    let mut count = 0;
    let mut literal = false;
    args.retain(|argument| {
        if literal {
            literal = false;
            return true;
        }
        if matches!(argument.as_str(), "--send" | "--send-binary") {
            literal = true;
            return true;
        }
        if flags.contains(&argument.as_str()) {
            count += 1;
            false
        } else {
            true
        }
    });
    count
}

fn execute(
    command: Command,
    stdin: &mut impl Read,
    live: &mut streaming::LiveOutput<'_>,
) -> Result<CommandOutput, CliError> {
    match command {
        Command::InstallAgentSkill { force } => agent::install(force),
        Command::CreateCollection { path, name } => collection::create(path, name),
        Command::ImportYaak {
            source,
            destination,
            workspace,
            allow_partial,
        } => collection::import_collection(
            ImportSource::Yaak,
            source,
            destination,
            workspace.as_deref(),
            allow_partial,
        ),
        Command::ImportPostman {
            source,
            destination,
            allow_partial,
        } => collection::import_collection(
            ImportSource::Postman,
            source,
            destination,
            None,
            allow_partial,
        ),
        Command::ImportCurl {
            input,
            name,
            parent,
            index,
            file,
        } => curl::import(&input, name, parent, index, file.as_deref(), stdin),
        Command::Validate { input } => collection::validate(&input, stdin),
        Command::GetCollection { input } => collection::get(&input, stdin),
        Command::SetCollection { input, update } => collection::set(&input, &update, stdin),
        Command::UnsetCollection { input, update } => collection::unset(&input, &update, stdin),
        Command::GetFolder { input, selector } => structure::get_folder(&input, &selector, stdin),
        Command::SetFolder {
            input,
            selector,
            update,
            description,
        } => structure::set_folder(&input, &selector, &update, &description, stdin),
        Command::UnsetFolder {
            input,
            selector,
            update,
        } => structure::unset_folder(&input, &selector, &update, stdin),
        Command::UnsetRequest {
            input,
            selector,
            update,
        } => request::unset(&input, &selector, &update, stdin),
        Command::ListRequests { input } => request::list(&input, stdin),
        Command::ListFolders { input } => structure::list_folders(&input, stdin),
        Command::ListEnvironments { input } => environment::list(&input, stdin),
        Command::Get {
            input,
            selector,
            environment,
            strict_variables,
        } => request::get(
            &input,
            &selector,
            environment.as_deref(),
            strict_variables,
            stdin,
        ),
        Command::Variables {
            input,
            selector,
            environment,
        } => request::variables(&input, &selector, environment.as_deref(), stdin),
        Command::Run {
            input,
            selector,
            environment,
            variables,
            variant,
            output,
            strict_variables,
            dry_run,
            show_headers,
            secret_provider_env,
            assertions,
            no_assertions,
            sends,
            stdin_format,
            timeout,
            max_messages,
        } => request::run(
            &input,
            &selector,
            &request::RunOptions {
                environment: environment.as_deref(),
                variables: &variables,
                variant: variant.as_ref(),
                output: output.as_ref(),
                strict_variables,
                dry_run,
                show_headers,
                secret_provider_env,
                assertions: &assertions,
                no_assertions,
                mode: live.mode,
                sends: &sends,
                stdin_format,
                timeout,
                max_messages,
            },
            stdin,
            live,
        ),
        Command::Variant {
            input,
            selector,
            action,
        } => variant::execute(&input, &selector, action, stdin),
        Command::Set {
            input,
            selector,
            update,
            description,
        } => request::update(&input, &selector, &update, &description, stdin),
        Command::Structure {
            input,
            operation_name,
            operation,
        } => structure::edit(&input, operation_name, *operation, stdin),
        Command::EnvironmentSet {
            input,
            environment,
            variable,
            description,
        } => match variable {
            Some((name, value)) => {
                environment::set_variable(&input, &environment, &name, value, stdin)
            }
            None => environment::set_description(&input, &environment, &description, stdin),
        },
        Command::EnvironmentUnset {
            input,
            environment,
            name,
            clear_description,
        } => {
            if clear_description {
                environment::unset_description(&input, &environment, stdin)
            } else {
                environment::unset_variable(
                    &input,
                    &environment,
                    name.as_deref().ok_or_else(|| {
                        CliError::invalid_arguments("invalid command; run 'probe --help' for usage")
                    })?,
                    stdin,
                )
            }
        }
        Command::EnvironmentCreate {
            input,
            name,
            extends,
        } => environment::create(&input, &name, extends, stdin),
        Command::EnvironmentDelete { input, environment } => {
            environment::delete(&input, &environment, stdin)
        }
        Command::EnvironmentRename {
            input,
            environment,
            name,
        } => environment::rename(&input, &environment, &name, stdin),
    }
}

fn versioned_json(mut value: serde_json::Value) -> serde_json::Value {
    value
        .as_object_mut()
        .expect("command JSON output must be an object")
        .insert("schemaVersion".to_owned(), json!(JSON_SCHEMA_VERSION));
    value
}

fn pretty_json(value: &serde_json::Value) -> String {
    let mut output =
        serde_json::to_string_pretty(value).expect("JSON value serialization cannot fail");
    output.push('\n');
    output
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use super::{INVALID_WORKSPACE_EXIT_CODE, run_with_stdin};

    #[test]
    fn agent_help_and_invalid_commands_follow_cli_output_contracts() {
        assert!(super::help().contains("agent skill install"));
        for args in [
            vec!["agent", "--help"],
            vec!["agent", "skill", "--help"],
            vec!["agent", "skill", "install", "-h"],
        ] {
            let output = super::run(args);
            assert_eq!(output.exit_code, 0);
            assert!(output.stderr.is_empty());
            assert!(output.stdout.contains("Usage: probe agent <COMMAND>"));
            assert!(output.stdout.contains("install [--force] [--json]"));
        }
        let output = super::run(["agent", "skill", "install", "--unknown", "--json"]);
        assert_eq!(output.exit_code, super::INVALID_ARGUMENTS_EXIT_CODE);
        assert!(output.stderr.is_empty());
        let json: serde_json::Value = serde_json::from_str(&output.stdout).unwrap();
        assert_eq!(json["schemaVersion"], super::JSON_SCHEMA_VERSION);
        assert_eq!(json["error"]["category"], "invalid_arguments");
    }

    #[test]
    fn validate_rejects_yaml_without_opencollection_headers() {
        let mut stdin = Cursor::new(b"{}\n");
        let output = run_with_stdin(["collection", "validate", "-", "--json"], &mut stdin);

        assert_eq!(output.exit_code, INVALID_WORKSPACE_EXIT_CODE);
        assert!(output.stdout.contains("invalid_workspace"));
    }
}
