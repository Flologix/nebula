//! `docs/AGENT_TOOLS.md`: whatever the person can do in Nebula, an agent can do for them, except handle credentials,
//! spend money, give consent or change its own permissions. The doc has a row for every command the app serves, with
//! the tool that does it or why it stays the person's, and names every tool the app gives its agents. A command added
//! without a row, a row left for a command that's gone, or a tool the doc doesn't name fails here.

use std::collections::BTreeSet;

const DOC: &str = include_str!("../../../docs/AGENT_TOOLS.md");
const LIB: &str = include_str!("../../../app/src-tauri/src/lib.rs");
const HOST_TOOLS: &str = include_str!("../../../app/src-tauri/src/host_tools.rs");

/// The commands the app serves: the names in `generate_handler![…]`.
fn commands() -> BTreeSet<String> {
    let start = LIB.find("generate_handler![").expect("lib.rs registers its commands") + "generate_handler![".len();
    let end = start + LIB[start..].find(']').unwrap();
    LIB[start..end].split(',').map(str::trim).filter(|n| !n.is_empty()).map(String::from).collect()
}

/// The tools in `host_tools::ALL`, read from its source.
fn tools() -> BTreeSet<String> {
    let start = HOST_TOOLS.find("pub const ALL").expect("host_tools.rs has ALL");
    let list = &HOST_TOOLS[start..];
    let list = &list[list.find("= [").unwrap() + 3..];
    let list = &list[..list.find("];").unwrap()];
    list.split(',').map(|n| n.trim().trim_matches('"')).filter(|n| !n.is_empty()).map(String::from).collect()
}

/// The command table's rows: the command and its last cell.
fn rows() -> Vec<(String, String)> {
    let table = &DOC[DOC.find("| Command | What it does | Agent |").expect("the doc has the command table")..];
    table
        .lines()
        .skip(2)
        .take_while(|l| l.starts_with('|'))
        .map(|l| {
            let cells: Vec<&str> = l.trim_matches('|').split(" | ").map(str::trim).collect();
            assert_eq!(cells.len(), 3, "a row has three cells: {l}");
            (cells[0].trim_matches('`').to_string(), cells[2].to_string())
        })
        .collect()
}

/// The names in backticks in `text`.
fn ticked(text: &str) -> Vec<&str> {
    text.split('`').skip(1).step_by(2).collect()
}

#[test]
fn every_command_the_app_serves_has_one_row_and_every_row_one_command() {
    let commands = commands();
    assert!(commands.len() > 100, "the scan found the commands");
    let rows = rows();
    let mut seen = BTreeSet::new();
    for (command, _) in &rows {
        assert!(seen.insert(command.clone()), "`{command}` has two rows in docs/AGENT_TOOLS.md");
    }
    let missing: Vec<_> = commands.difference(&seen).collect();
    assert!(missing.is_empty(), "commands with no row in docs/AGENT_TOOLS.md (a tool, or why it's the person's): {missing:?}");
    let gone: Vec<_> = seen.difference(&commands).collect();
    assert!(gone.is_empty(), "rows in docs/AGENT_TOOLS.md for commands the app doesn't serve: {gone:?}");
}

#[test]
fn every_row_says_who_does_it() {
    for (command, agent) in rows() {
        let known = ["tool: ", "tool (planned): ", "own tools", "person's: ", "page", "open"];
        assert!(known.iter().any(|k| agent.starts_with(k)), "`{command}`'s row says neither a tool nor whose it is: {agent}");
        if agent.starts_with("tool") {
            assert!(!ticked(&agent).is_empty(), "`{command}`'s row names no tool: {agent}");
        }
    }
}

#[test]
fn the_doc_names_every_tool_as_built_and_only_those() {
    let tools = tools();
    let built: BTreeSet<String> = rows()
        .iter()
        .filter(|(_, agent)| agent.starts_with("tool: "))
        .flat_map(|(_, agent)| ticked(agent).into_iter().map(String::from).collect::<Vec<_>>())
        .collect();
    let unbuilt: Vec<_> = built.difference(&tools).collect();
    assert!(unbuilt.is_empty(), "rows name these as built tools, but host_tools::ALL hasn't them: {unbuilt:?}");
    let tool_table = &DOC[DOC.find("| Tool | Chats | Card |").expect("the doc has the tool table")..];
    let listed: BTreeSet<&str> =
        tool_table.lines().skip(2).take_while(|l| l.starts_with('|')).flat_map(|l| ticked(l).into_iter().take(1)).collect();
    for tool in &tools {
        assert!(listed.contains(tool.as_str()), "`{tool}` is in host_tools::ALL but not in docs/AGENT_TOOLS.md's tool table");
    }
}
