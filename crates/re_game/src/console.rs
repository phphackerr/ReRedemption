#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConsoleCommandScope {
    Command,
    Cheat,
    Alias,
    PortDebug,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ConsoleCommandSpec {
    pub name: &'static str,
    pub scope: ConsoleCommandScope,
    pub source: &'static str,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedConsoleLine {
    pub command: String,
    pub args: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConsoleOutputKind {
    Normal,
    Debug,
    Error,
    Exception,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConsoleOutputLine {
    pub kind: ConsoleOutputKind,
    pub text: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConsoleCommandStatus {
    Empty,
    Handled,
    Unknown,
    NotImplemented,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConsoleCommandOutcome {
    pub input: String,
    pub parsed: Option<ParsedConsoleLine>,
    pub spec: Option<ConsoleCommandSpec>,
    pub status: ConsoleCommandStatus,
}

#[derive(Debug, Clone)]
pub struct ConsoleRuntime {
    history: Vec<String>,
    output: Vec<ConsoleOutputLine>,
    max_output_lines: usize,
    /// How many lines have ever been printed.
    printed_lines: usize,
    debug_messages_enabled: bool,
    error_messages_enabled: bool,
}

pub const CONSOLE_COMMANDS: &[ConsoleCommandSpec] = &[
    game_command("commands"),
    game_command("framerate"),
    game_command("soundcache"),
    game_command("addthing"),
    game_command("playmusic"),
    game_command("stopmusic"),
    game_command("musicvolume"),
    game_command("playambient"),
    game_command("stopambient"),
    game_command("ambientvolume"),
    game_command("adddiscipline"),
    game_command("castdiscipline"),
    game_command("maxfps"),
    game_command("timescale"),
    game_command("pause"),
    game_command("resume"),
    game_command("fog"),
    game_command("shadow"),
    game_command("vertexlight"),
    game_command("thinglights"),
    game_command("zclip"),
    game_command("modellod"),
    game_command("lightblobs"),
    game_command("numshadows"),
    game_command("gamma"),
    game_command("prelights"),
    game_command("cash"),
    game_command("echo"),
    game_command("whereis"),
    game_command("jump"),
    game_command("scenelist"),
    game_command("revive"),
    cheat("god"),
    cheat("xp"),
    cheat("ai"),
    cheat("aitrace"),
    cheat("freecasting"),
    cheat("addalldisciplines"),
    cheat("particles"),
    cheat("heads"),
    cheat("loadpath"),
    cheat("savepath"),
    cheat("statustest"),
    cheat("changescene"),
    cheat("advance"),
    cheat("changechronicle"),
    cheat("getcls"),
    cheat("stakeme"),
    cheat("sky"),
    cheat("speed"),
    cheat("freeammo"),
    cheat("combatmessages"),
    alias("idkfa"),
    cheat("frenzyme"),
    cheat("killme"),
    cheat("damageme"),
    cheat("diseaseme"),
    cheat("poisonme"),
    cheat("scaleme"),
    cheat("embraceme"),
    cheat("advancement"),
    cheat("aura"),
    cheat("dropcash"),
    cheat("vault"),
    cheat("camtest"),
    cheat("setsoak"),
    cheat("shapeshift"),
    cheat("getchronflag"),
    cheat("setchronflag"),
    cheat("clearchronflag"),
    cheat("netstat"),
    cheat("read"),
    cheat("shell"),
    cheat("emit"),
    cheat("roomtype"),
    cheat("autoswitchtest"),
    cheat("totals"),
    cheat("enemycount"),
    cheat("throwgib"),
    cheat("setdetect"),
    cheat("sethide"),
    cheat("freeze"),
    cheat("hands"),
    cheat("stcmd"),
    cheat("stcmd2"),
    cheat("team"),
    cheat("maxopenedlocs"),
    cheat("noitemstatchecks"),
    cheat("endgame"),
    cheat("pack"),
    cheat("ping"),
    cheat("rename"),
    cheat("humanity"),
];

pub const PORT_DEBUG_CONSOLE_COMMANDS: &[ConsoleCommandSpec] = &[
    port_debug("help"),
    port_debug("map"),
    port_debug("loadscene"),
    port_debug("level"),
    port_debug("loadlevel"),
    port_debug("chronicle"),
    port_debug("loadchronicle"),
    port_debug("scene"),
    port_debug("reload"),
    port_debug("whereis"),
    port_debug("exits"),
    port_debug("routes"),
    port_debug("cam_speed"),
    port_debug("teleport"),
    port_debug("tp"),
    port_debug("lookat"),
    port_debug("gamma"),
    port_debug("gammaramp"),
    port_debug("stats"),
    port_debug("quit"),
    port_debug("exit"),
];

const DEFAULT_MAX_OUTPUT_LINES: usize = 256;

const fn game_command(name: &'static str) -> ConsoleCommandSpec {
    ConsoleCommandSpec {
        name,
        scope: ConsoleCommandScope::Command,
        source: "console command table",
    }
}

const fn cheat(name: &'static str) -> ConsoleCommandSpec {
    ConsoleCommandSpec {
        name,
        scope: ConsoleCommandScope::Cheat,
        source: "console cheat table",
    }
}

const fn alias(name: &'static str) -> ConsoleCommandSpec {
    ConsoleCommandSpec {
        name,
        scope: ConsoleCommandScope::Alias,
        source: "console alias table",
    }
}

const fn port_debug(name: &'static str) -> ConsoleCommandSpec {
    ConsoleCommandSpec {
        name,
        scope: ConsoleCommandScope::PortDebug,
        source: "ReRedemption debug console",
    }
}

pub(crate) fn find_game_console_command(name: &str) -> Option<&'static ConsoleCommandSpec> {
    CONSOLE_COMMANDS
        .iter()
        .find(|command| command.name.eq_ignore_ascii_case(name))
}

pub(crate) fn find_console_command(name: &str) -> Option<&'static ConsoleCommandSpec> {
    find_game_console_command(name).or_else(|| {
        PORT_DEBUG_CONSOLE_COMMANDS
            .iter()
            .find(|command| command.name.eq_ignore_ascii_case(name))
    })
}

pub fn parse_console_line(line: &str) -> Option<ParsedConsoleLine> {
    let tokens = tokenize_console_line(line);
    let (command, args) = tokens.split_first()?;
    Some(ParsedConsoleLine {
        command: command.to_ascii_lowercase(),
        args: args.to_vec(),
    })
}

fn tokenize_console_line(line: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut quote = None;
    let mut chars = line.trim().chars().peekable();
    while let Some(ch) = chars.next() {
        if let Some(quote_ch) = quote {
            if ch == '\\'
                && chars
                    .peek()
                    .is_some_and(|next| *next == quote_ch || *next == '\\')
            {
                current.push(chars.next().unwrap());
                continue;
            }
        }
        match quote {
            Some(quote_ch) if ch == quote_ch => quote = None,
            Some(_) => current.push(ch),
            None if ch == '"' || ch == '\'' => quote = Some(ch),
            None if ch.is_whitespace() => {
                if !current.is_empty() {
                    tokens.push(std::mem::take(&mut current));
                }
            }
            None => current.push(ch),
        }
    }
    if !current.is_empty() {
        tokens.push(current);
    }
    tokens
}

impl Default for ConsoleRuntime {
    fn default() -> Self {
        Self::new()
    }
}

impl ConsoleRuntime {
    pub fn new() -> Self {
        Self::with_max_output_lines(DEFAULT_MAX_OUTPUT_LINES)
    }

    pub(crate) fn with_max_output_lines(max_output_lines: usize) -> Self {
        Self {
            history: Vec::new(),
            output: Vec::new(),
            max_output_lines,
            printed_lines: 0,
            debug_messages_enabled: true,
            error_messages_enabled: true,
        }
    }

    pub fn history(&self) -> &[String] {
        &self.history
    }

    pub fn output(&self) -> &[ConsoleOutputLine] {
        &self.output
    }

    pub fn printed_lines(&self) -> usize {
        self.printed_lines
    }

    /// The lines still kept of those printed since `seen` of them were.
    pub fn output_since(&self, seen: usize) -> &[ConsoleOutputLine] {
        let new = self.printed_lines.saturating_sub(seen);
        &self.output[self.output.len().saturating_sub(new)..]
    }

    pub fn clear(&mut self) {
        self.output.clear();
    }

    pub fn record_input_line(&mut self, line: &str) -> Option<ParsedConsoleLine> {
        let input = line.trim();
        let parsed = parse_console_line(input)?;
        self.history.push(input.to_owned());
        Some(parsed)
    }

    pub fn print(&mut self, text: impl Into<String>) {
        self.push_output(ConsoleOutputKind::Normal, text.into());
    }

    pub(crate) fn print_debug(&mut self, text: impl Into<String>) {
        if self.debug_messages_enabled {
            self.push_output(ConsoleOutputKind::Debug, text.into());
        }
    }

    pub fn print_error(&mut self, text: impl Into<String>) {
        if self.error_messages_enabled {
            self.push_output(ConsoleOutputKind::Error, text.into());
        }
    }

    pub fn execute_line(&mut self, line: &str) -> ConsoleCommandOutcome {
        let input = line.trim().to_owned();
        let Some(parsed) = parse_console_line(&input) else {
            return ConsoleCommandOutcome {
                input,
                parsed: None,
                spec: None,
                status: ConsoleCommandStatus::Empty,
            };
        };

        self.history.push(input.clone());
        let spec = find_console_command(&parsed.command).copied();
        let status = match parsed.command.as_str() {
            "commands" | "help" => {
                self.print(command_catalog_line());
                ConsoleCommandStatus::Handled
            }
            "echo" => {
                self.print(parsed.args.join(" "));
                ConsoleCommandStatus::Handled
            }
            "clear" => {
                self.clear();
                ConsoleCommandStatus::Handled
            }
            _ if spec.is_some() => {
                self.print_debug(format!(
                    "{}: command registered but not implemented",
                    parsed.command
                ));
                ConsoleCommandStatus::NotImplemented
            }
            _ => {
                self.print_error(format!("unknown command: {}", parsed.command));
                ConsoleCommandStatus::Unknown
            }
        };

        ConsoleCommandOutcome {
            input,
            parsed: Some(parsed),
            spec,
            status,
        }
    }

    fn push_output(&mut self, kind: ConsoleOutputKind, text: String) {
        if self.max_output_lines == 0 {
            return;
        }
        self.output.push(ConsoleOutputLine { kind, text });
        self.printed_lines += 1;
        if self.output.len() > self.max_output_lines {
            let overflow = self.output.len() - self.max_output_lines;
            self.output.drain(0..overflow);
        }
    }
}

fn command_catalog_line() -> String {
    let mut names = CONSOLE_COMMANDS
        .iter()
        .chain(PORT_DEBUG_CONSOLE_COMMANDS.iter())
        .map(|command| command.name)
        .collect::<Vec<_>>();
    names.sort_unstable();
    names.dedup();
    names.join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_commands_case_insensitively() {
        let command = find_game_console_command("PlayMusic").unwrap();

        assert_eq!(command.name, "playmusic");
        assert_eq!(command.scope, ConsoleCommandScope::Command);
    }

    #[test]
    fn catalog_keeps_script_bridge_commands() {
        assert!(find_game_console_command("stcmd").is_some());
        assert!(find_game_console_command("stcmd2").is_some());
    }

    #[test]
    fn finds_port_debug_commands_case_insensitively() {
        let command = find_console_command("CAM_SPEED").unwrap();

        assert_eq!(command.name, "cam_speed");
        assert_eq!(command.scope, ConsoleCommandScope::PortDebug);
    }

    #[test]
    fn parses_command_line_with_quotes() {
        let parsed = parse_console_line(r#"playmusic "Music\A Long Track.mp3" 80"#).unwrap();

        assert_eq!(parsed.command, "playmusic");
        assert_eq!(parsed.args, vec![r"Music\A Long Track.mp3", "80"]);
    }

    #[test]
    fn ignores_empty_console_line() {
        assert_eq!(parse_console_line("   "), None);
    }

    #[test]
    fn runtime_executes_echo_and_keeps_history() {
        let mut console = ConsoleRuntime::new();

        let outcome = console.execute_line(r#"echo "hello world""#);

        assert_eq!(outcome.status, ConsoleCommandStatus::Handled);
        assert_eq!(console.history(), &[r#"echo "hello world""#.to_owned()]);
        assert_eq!(
            console.output(),
            &[ConsoleOutputLine {
                kind: ConsoleOutputKind::Normal,
                text: "hello world".to_owned()
            }]
        );
    }

    #[test]
    fn runtime_lists_command_catalog() {
        let mut console = ConsoleRuntime::new();

        let outcome = console.execute_line("commands");

        assert_eq!(outcome.status, ConsoleCommandStatus::Handled);
        let text = &console.output()[0].text;
        assert!(text.contains("changescene"));
        assert!(text.contains("map"));
        assert!(text.contains("cam_speed"));
        assert!(text.contains("stcmd"));
        assert!(text.contains("whereis"));
    }

    #[test]
    fn runtime_distinguishes_unknown_from_not_implemented() {
        let mut console = ConsoleRuntime::new();

        let not_implemented = console.execute_line("playmusic track.mp3");
        let unknown = console.execute_line("re_missing_command");

        assert_eq!(not_implemented.status, ConsoleCommandStatus::NotImplemented);
        assert_eq!(
            not_implemented.spec.unwrap().scope,
            ConsoleCommandScope::Command
        );
        assert_eq!(unknown.status, ConsoleCommandStatus::Unknown);
        assert_eq!(
            console.output().last().unwrap(),
            &ConsoleOutputLine {
                kind: ConsoleOutputKind::Error,
                text: "unknown command: re_missing_command".to_owned()
            }
        );
    }

    #[test]
    fn runtime_caps_output_buffer() {
        let mut console = ConsoleRuntime::with_max_output_lines(2);

        console.print("one");
        console.print("two");
        console.print("three");

        assert_eq!(console.output().len(), 2);
        assert_eq!(console.output()[0].text, "two");
        assert_eq!(console.output()[1].text, "three");
        // Whoever has seen them all still sees those printed later.
        assert!(console.output_since(console.printed_lines()).is_empty());
        let seen = console.printed_lines();
        console.print("four");
        assert_eq!(console.output_since(seen).len(), 1);
        assert_eq!(console.output_since(seen)[0].text, "four");
        assert_eq!(console.output_since(0).len(), 2);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ConsoleOperation {
    #[default]
    Print,
    Clear,
    Execute,
    Format(u32),
    /// Tells of a change in the quest log.
    QuestsChanged,
}
