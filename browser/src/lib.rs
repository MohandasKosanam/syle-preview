//! Versioned, copy-only bridge between the worker and the safe Rust browser frontend.
use std::cell::RefCell;
use std::fmt::Write;
use std::path::Path;

use syle::browser::{self, BrowserProgram, CompileError, MAX_INPUT_BYTES, MAX_SOURCE_BYTES};
use syle::source::{Diagnostic, Span};
use syle::{Edition, Timings, compile_edition, formatter, ir::Profile};

#[derive(Default)]
struct State {
    request: Vec<u8>,
    prepared: Option<(BrowserProgram, Vec<u8>)>,
    response: Vec<u8>,
}

thread_local! {
    static STATE: RefCell<State> = RefCell::new(State::default());
}

// This crate only links to wasm32. The worker copies bytes into and out of
// these owned buffers. Rust never dereferences a caller-supplied pointer.
#[unsafe(no_mangle)]
pub extern "C" fn syle_abi_version() -> u32 {
    2
}

#[unsafe(no_mangle)]
pub extern "C" fn syle_alloc(size: u32) -> u32 {
    STATE.with_borrow_mut(|state| {
        *state = State::default();
        let size = size as usize;
        if size > MAX_SOURCE_BYTES + MAX_INPUT_BYTES {
            return 0;
        }
        state.request.resize(size, 0);
        state.request.as_mut_ptr() as u32
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn syle_compile(profile: u32, source_size: u32) -> u32 {
    STATE.with_borrow_mut(|state| {
        state.prepared = None;
        let request = std::mem::take(&mut state.request);
        let source_size = source_size as usize;
        let Some(input_size) = request.len().checked_sub(source_size) else {
            return state.failed_request();
        };
        let edition = match profile {
            0 => Edition::Genesis,
            1 => Edition::Evolution,
            _ => return state.failed_request(),
        };
        if source_size > MAX_SOURCE_BYTES || input_size > MAX_INPUT_BYTES {
            state.respond(
                "limit",
                "",
                "Browser source or input limit exceeded.\n",
                None,
                None,
                None,
            );
            return 0;
        }
        let (source, input) = request.split_at(source_size);
        let Ok(source) = std::str::from_utf8(source) else {
            return state.failed_request();
        };
        match browser::compile(source, edition) {
            Ok(program) => {
                state.prepared = Some((program, input.to_vec()));
                state.respond("ok", "", "", None, None, None);
                1
            }
            Err(CompileError::Diagnostic(diag)) => {
                state.diagnostic("compile-error", source, &diag);
                0
            }
            Err(CompileError::Unsupported(diag)) => {
                state.diagnostic("unsupported", source, &diag);
                0
            }
            Err(CompileError::Limit(message)) => {
                state.respond("limit", "", message, None, None, None);
                0
            }
        }
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn syle_format(profile: u32, source_size: u32) -> u32 {
    STATE.with_borrow_mut(|state| {
        state.prepared = None;
        let request = std::mem::take(&mut state.request);
        let source_size = source_size as usize;
        if request.len() != source_size {
            return state.failed_request();
        }
        let edition = match profile {
            0 => Edition::Genesis,
            1 => Edition::Evolution,
            _ => return state.failed_request(),
        };
        if source_size > MAX_SOURCE_BYTES {
            state.respond(
                "limit",
                "",
                "Browser source limit exceeded.\n",
                None,
                None,
                None,
            );
            return 0;
        }
        let Ok(source) = std::str::from_utf8(&request) else {
            return state.failed_request();
        };
        let program =
            match compile_edition(&request, Profile::P64, edition, &mut Timings::default()) {
                Ok(program) => program,
                Err(error) => {
                    state.diagnostic("compile-error", source, &error);
                    return 0;
                }
            };
        match formatter::format_unit(&request, edition, true) {
            Ok(formatted) if formatted.len() <= MAX_SOURCE_BYTES => {
                let verified = compile_edition(
                    formatted.as_bytes(),
                    Profile::P64,
                    edition,
                    &mut Timings::default(),
                )
                .is_ok_and(|candidate| syle::same_meaning(&program, &candidate));
                if !verified {
                    let error = Diagnostic::new(
                        "G006",
                        "formatter",
                        Span::default(),
                        "Formatted source failed semantic validation.",
                    );
                    state.diagnostic("compile-error", source, &error);
                    return 0;
                }
                state.respond("ok", "", "", None, None, Some(&formatted));
                1
            }
            Ok(_) => {
                state.respond(
                    "limit",
                    "",
                    "Formatted source exceeds the 32 KiB browser limit.\n",
                    None,
                    None,
                    None,
                );
                0
            }
            Err(error) => {
                state.diagnostic("compile-error", source, &error);
                0
            }
        }
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn syle_execute() {
    STATE.with_borrow_mut(|state| {
        let Some((program, input)) = state.prepared.take() else {
            state.failed_request();
            return;
        };
        let outcome = match program.run(&input) {
            Ok(outcome) => outcome,
            Err(message) => {
                state.respond("limit", "", message, None, None, None);
                return;
            }
        };
        let Ok(stdout) = std::str::from_utf8(&outcome.stdout) else {
            state.failed_request();
            return;
        };
        if outcome.limited {
            state.respond(
                "limit",
                stdout,
                "Browser execution stopped at a resource limit.\n",
                None,
                None,
                None,
            );
        } else if let Some(fault) = outcome.fault {
            state.respond(
                "runtime-error",
                stdout,
                &format!("{fault}\n"),
                Some(1),
                None,
                None,
            );
        } else {
            state.respond("ok", stdout, "", Some(0), None, None);
        }
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn syle_response_ptr() -> u32 {
    STATE.with_borrow(|state| state.response.as_ptr() as u32)
}

#[unsafe(no_mangle)]
pub extern "C" fn syle_response_len() -> u32 {
    STATE.with_borrow(|state| state.response.len() as u32)
}

impl State {
    fn failed_request(&mut self) -> u32 {
        self.respond(
            "unavailable",
            "",
            "Invalid browser compiler request.\n",
            None,
            None,
            None,
        );
        0
    }

    fn diagnostic(&mut self, status: &str, source: &str, error: &Diagnostic) {
        let stderr = error.render(Path::new("playground.syl"), source.as_bytes());
        self.respond(status, "", &stderr, None, Some((source, error)), None);
    }

    fn respond(
        &mut self,
        status: &str,
        stdout: &str,
        stderr: &str,
        exit: Option<u8>,
        diagnostic: Option<(&str, &Diagnostic)>,
        formatted: Option<&str>,
    ) {
        let mut json = String::new();
        json.push_str("{\"status\":");
        json_string(&mut json, status);
        json.push_str(",\"stdout\":");
        json_string(&mut json, stdout);
        json.push_str(",\"stderr\":");
        json_string(&mut json, stderr);
        json.push_str(",\"exit\":");
        match exit {
            Some(code) => write!(json, "{code}").expect("String write"),
            None => json.push_str("null"),
        }
        json.push_str(",\"diagnostic\":");
        match diagnostic {
            Some((source, error)) => json_diagnostic(&mut json, source, error),
            None => json.push_str("null"),
        }
        json.push_str(",\"formatted\":");
        match formatted {
            Some(source) => json_string(&mut json, source),
            None => json.push_str("null"),
        }
        json.push('}');
        self.response = json.into_bytes();
    }
}

fn json_diagnostic(json: &mut String, source: &str, error: &Diagnostic) {
    let mut start = error.span.start.min(source.len());
    while !source.is_char_boundary(start) {
        start -= 1;
    }
    let mut end = error.span.end.clamp(start, source.len());
    while !source.is_char_boundary(end) {
        end += 1;
    }
    let prefix = &source[..start];
    let line = prefix.bytes().filter(|&byte| byte == b'\n').count() + 1;
    let column = prefix.rsplit('\n').next().unwrap_or("").chars().count() + 1;
    json.push_str("{\"code\":");
    json_string(json, error.code);
    json.push_str(",\"message\":");
    json_string(json, &error.message);
    write!(
        json,
        ",\"line\":{line},\"column\":{column},\"start\":{start},\"end\":{end}}}"
    )
    .expect("String write");
}

fn json_string(json: &mut String, content: &str) {
    json.push('"');
    for ch in content.chars() {
        match ch {
            '"' => json.push_str("\\\""),
            '\\' => json.push_str("\\\\"),
            '\n' => json.push_str("\\n"),
            '\r' => json.push_str("\\r"),
            '\t' => json.push_str("\\t"),
            ch if ch < ' ' => write!(json, "\\u{:04x}", u32::from(ch)).expect("String write"),
            ch => json.push(ch),
        }
    }
    json.push('"');
}
