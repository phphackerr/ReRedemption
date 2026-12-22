//! Checks the script machine against a record of the same scripts run on a real Java machine.
//!
//! The record is made by `tools/script_trace/ScriptTrace.java`: every method of every script
//! class run with the engine played by dice. Each run is repeated here with the engine giving
//! the same answers, and has to ask it the same things in the same order.

use super::*;
use crate::StubCodexHost;
use std::collections::{BTreeSet, VecDeque};

/// One thing asked of the engine, or a roll of the dice.
#[derive(Debug, Clone)]
struct Asked {
    name: String,
    args: Vec<String>,
    answer: String,
}

#[derive(Default)]
struct ReplayHost {
    stub: StubCodexHost,
    expected: VecDeque<Asked>,
    texts: BTreeMap<u32, String>,
    handles: BTreeMap<String, u32>,
    objects: BTreeMap<String, u32>,
    parted: Option<String>,
}

impl ReplayHost {
    fn next(&mut self) -> Option<Asked> {
        while let Some(asked) = self.expected.pop_front() {
            if !asked.name.starts_with("CodexConsole.") {
                return Some(asked);
            }
        }
        None
    }

    fn part(&mut self, how: String) {
        self.parted.get_or_insert(how);
    }

    fn handle(&mut self, text: &str) -> u32 {
        if let Some(&handle) = self.handles.get(text) {
            return handle;
        }
        let handle = 0x7000_0000 + self.handles.len() as u32;
        self.handles.insert(text.to_owned(), handle);
        self.texts.insert(handle, text.to_owned());
        handle
    }

    fn value(&mut self, text: &str) -> CodexHostValue {
        let rest = text.get(1..).unwrap_or_default();
        match text.as_bytes().first() {
            Some(b'V') => CodexHostValue::Void,
            Some(b'I') => CodexHostValue::Int(rest.parse().unwrap()),
            Some(b'F') => CodexHostValue::FloatBits(u32::from_str_radix(rest, 16).unwrap()),
            Some(b'S') => CodexHostValue::Object(self.handle(&unhex(rest))),
            Some(b'A') => {
                let mut bits = rest.split(',').map(|v| u32::from_str_radix(v, 16).unwrap());
                CodexHostValue::FloatArray3([(); 3].map(|()| bits.next().unwrap()))
            }
            Some(b'O') => self
                .objects
                .get(text)
                .map_or(CodexHostValue::Null, |&h| CodexHostValue::Object(h)),
            _ => CodexHostValue::Null,
        }
    }

    fn text(&self, value: CodexHostValue) -> String {
        match value {
            CodexHostValue::Void => "V".into(),
            CodexHostValue::Boolean(v) => format!("I{}", i32::from(v)),
            CodexHostValue::Int(v) => format!("I{v}"),
            CodexHostValue::Long(v) => format!("J{v}"),
            CodexHostValue::FloatBits(v) => format!("F{v:x}"),
            CodexHostValue::DoubleBits(v) => format!("D{v:x}"),
            CodexHostValue::Object(h) => match self.texts.get(&h) {
                Some(text) => {
                    let hex = text.bytes().map(|b| format!("{b:02x}"));
                    format!("S{}", hex.collect::<String>())
                }
                None => "O".into(),
            },
            CodexHostValue::Array(_) => "A".into(),
            CodexHostValue::FloatArray3(v) | CodexHostValue::FloatArray3Handle(_, v) => {
                format!("A{:x},{:x},{:x}", v[0], v[1], v[2])
            }
            CodexHostValue::Null => "0".into(),
        }
    }
}

fn unhex(text: &str) -> String {
    let byte = |i: usize| u8::from_str_radix(&text[i..i + 2], 16).unwrap();
    String::from_utf8((0..text.len()).step_by(2).map(byte).collect()).unwrap()
}

/// `got` may know no more of a thing than that it is an object, or an array.
fn same(expected: &str, got: &str) -> bool {
    expected == got
        || (got == "O" && expected.starts_with('O'))
        || (got == "A" && expected.starts_with('A'))
}

impl CodexHost for ReplayHost {
    fn call_native(&mut self, call: CodexNativeCall<'_>) -> CodexNativeOutcome {
        if call.class_name == "CodexConsole" || self.parted.is_some() {
            return self.stub.call_native(call);
        }
        let name = format!(
            "{}.{}{}",
            call.class_name, call.method_name, call.descriptor
        );
        let mut args = Vec::new();
        for (i, &arg) in call.args.iter().enumerate() {
            args.push(match arg {
                CodexHostValue::Object(_) if i == 0 && !call.static_method => "I0".to_owned(),
                arg => self.text(arg),
            });
        }
        let Some(asked) = self.next() else {
            self.part(format!("more\t{name}\t{}", args.join(" ")));
            return self.stub.call_native(call);
        };
        if asked.name != name {
            self.part(format!("other call\t{name}\tnot {}", asked.name));
            return self.stub.call_native(call);
        }
        if asked.args.len() != args.len() || !asked.args.iter().zip(&args).all(|(a, b)| same(a, b))
        {
            self.part(format!(
                "other arguments\t{name}\t{}\tnot {}",
                args.join(" "),
                asked.args.join(" ")
            ));
        }
        CodexNativeOutcome::Returned(self.value(&asked.answer))
    }

    fn register_string(&mut self, handle: u32, value: String) {
        self.texts.insert(handle, value);
    }

    fn string_text(&self, handle: u32) -> Option<String> {
        self.texts.get(&handle).cloned()
    }

    fn intern_string(&mut self, value: String) -> Option<u32> {
        Some(self.handle(&value))
    }

    fn next_script_random(&mut self) -> f64 {
        if self.parted.is_some() {
            return 0.5;
        }
        match self.next() {
            Some(asked) if asked.name == "random" => {
                f64::from_bits(u64::from_str_radix(&asked.answer, 16).unwrap())
            }
            asked => {
                let instead = asked.map_or("nothing".to_owned(), |asked| asked.name);
                self.part(format!("other call\trandom\tnot {instead}"));
                0.5
            }
        }
    }
}

impl Clone for ReplayHost {
    fn clone(&self) -> Self {
        Self {
            stub: self.stub.clone(),
            texts: self.texts.clone(),
            ..Self::default()
        }
    }
}

struct Run {
    method: String,
    args: Vec<String>,
    asked: VecDeque<Asked>,
    end: String,
}

fn words(text: &str) -> Vec<String> {
    text.split_whitespace().map(str::to_owned).collect()
}

fn read_case(lines: &[&str]) -> Vec<Run> {
    let mut runs = Vec::<Run>::new();
    for line in lines {
        let part = line.split('\t').collect::<Vec<_>>();
        match part[0] {
            "M" => runs.push(Run {
                method: part[1].to_owned(),
                args: words(part[2]),
                asked: VecDeque::new(),
                end: String::new(),
            }),
            "C" | "N" => runs.last_mut().unwrap().asked.push_back(Asked {
                name: part[1].to_owned(),
                args: words(if part[0] == "C" { part[2] } else { "" }),
                answer: part.last().unwrap().to_string(),
            }),
            _ => runs.last_mut().unwrap().end = line.to_string(),
        }
    }
    runs
}

/// Repeats the runs on one object. Says where it went another way, if it did.
fn replay(
    template: &CodexScriptRuntime<ReplayHost>,
    class: &str,
    runs: Vec<Run>,
) -> Option<String> {
    let mut runtime = template.clone();
    let object = runtime.allocate_object_handle();
    runtime.set_object_int_field(object, "Codex", "guid", "I", 1000);
    for run in runs {
        let answers = run.asked.iter().map(|asked| asked.answer.clone());
        for text in answers.chain(run.args.iter().cloned()) {
            if !text.starts_with('O') || runtime.host.objects.contains_key(&text) {
                continue;
            }
            let handle = runtime.allocate_object_handle();
            if let Some((_, guid)) = text.split_once(':') {
                let guid = guid.parse().unwrap();
                runtime.set_object_int_field(handle, "Codex", "guid", "I", guid);
            }
            runtime.host.objects.insert(text, handle);
        }
        let mut args = Vec::new();
        for text in &run.args {
            args.push(match runtime.host.value(text) {
                CodexHostValue::FloatArray3(bits) => {
                    let values = bits.map(|bits| VmValue::Float(f32::from_bits(bits)));
                    runtime.heap.push(VmArray {
                        values: values.to_vec(),
                    });
                    CodexHostValue::Array(runtime.heap.len() as u32 - 1)
                }
                value => value,
            });
        }
        let (name, descriptor) = run.method.split_at(run.method.find('(').unwrap());
        let at = format!("{class}\t{name}{descriptor}");
        let fixed = {
            let loaded = find_class(&template.classes, &template.class_map, class)?;
            let mut methods = loaded.class.methods.iter();
            methods
                .find(|m| m.name == name && m.descriptor == descriptor)?
                .static_method
        };
        runtime.host.expected = run.asked;
        let done = if fixed {
            runtime.invoke(class, name, descriptor, &args)
        } else {
            runtime.invoke_instance(class, name, descriptor, object, &args)
        };
        let Some(done) = done else {
            return Some(format!("{at}\tnot started"));
        };
        if run.end == "L" {
            return None;
        }
        let thrown = run.end.strip_prefix("X\t");
        let stopped = !matches!(
            done.exit,
            CodexScriptExit::ReturnedVoid | CodexScriptExit::ReturnedValue
        );
        if let Some(how) = runtime.host.parted.take() {
            // What comes after an error of the script's own is told apart from the rest.
            return Some(match thrown {
                Some(error) if how.starts_with("more") => {
                    format!("{at}\tgoes on after {error}\t{how}")
                }
                _ => format!("{at}\t{how}"),
            });
        }
        if let Some(error) = thrown {
            return match runtime.host.next() {
                Some(asked) => Some(format!("{at}\tless\t{}", asked.name)),
                None if stopped => None,
                None => Some(format!("{at}\tdoes not mind {error}")),
            };
        }
        if stopped {
            return Some(format!(
                "{at}\tstopped\t{:?} opcode={:02x} pc={}",
                done.exit, done.opcode, done.pc
            ));
        }
        if let Some(asked) = runtime.host.next() {
            return Some(format!("{at}\tless\t{}", asked.name));
        }
        let expected = run.end.strip_prefix("R\t").unwrap_or_default();
        let got = done.return_value.map(|value| runtime.host.text(value));
        let got = got.unwrap_or_default();
        if !same(expected, &got) {
            return Some(format!("{at}\tother result\t{got}\tnot {expected}"));
        }
    }
    None
}

/// `SCRIPT_TRACE` is a folder of records, `GAME_DATA` where the game's files are. Every run
/// that goes another way is written next to its record.
#[test]
#[ignore = "GAME_DATA and SCRIPT_TRACE"]
fn scripts_ask_the_engine_what_java_has_them_ask() {
    let folder = std::path::PathBuf::from(std::env::var("SCRIPT_TRACE").unwrap());
    let mut provider = AssetProvider::new();
    re_assets::mount_default_game_data(&mut provider, std::env::var("GAME_DATA").unwrap()).unwrap();
    let template = CodexScriptRuntime::load_with_host(&provider, |catalog| ReplayHost {
        stub: StubCodexHost::new(catalog),
        ..Default::default()
    })
    .unwrap();
    let mut records = std::fs::read_dir(&folder)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| {
            let name = path.file_name().unwrap().to_string_lossy();
            name.starts_with("trace") && name.ends_with(".txt")
        })
        .collect::<Vec<_>>();
    records.sort();
    let (mut cases, mut parted, mut classes) = (0, 0, BTreeSet::new());
    std::thread::scope(|scope| {
        let workers = records
            .iter()
            .map(|path| {
                let template = &template;
                scope.spawn(move || {
                    let record = std::fs::read_to_string(path).unwrap();
                    let mut lines = record.lines().peekable();
                    let (mut cases, mut found) = (0, Vec::new());
                    while let Some(head) = lines.next() {
                        let class = head.strip_prefix("T\t").unwrap();
                        let mut case = Vec::new();
                        while let Some(line) = lines.next_if(|line| !line.starts_with("T\t")) {
                            case.push(line);
                        }
                        cases += 1;
                        found.extend(replay(template, class, read_case(&case)));
                    }
                    let out = path.with_extension("parted");
                    std::fs::write(out, found.join("\n") + "\n").unwrap();
                    (cases, found)
                })
            })
            .collect::<Vec<_>>();
        for worker in workers {
            let (seen, found) = worker.join().unwrap();
            cases += seen;
            parted += found.len();
            classes.extend(
                found
                    .iter()
                    .map(|f| f.split('\t').next().unwrap().to_owned()),
            );
        }
    });
    println!(
        "{cases} runs, {parted} went another way, in {} classes",
        classes.len()
    );
    assert!(
        cases > 0 && parted == 0,
        "{parted} of {cases} runs went another way"
    );
}
