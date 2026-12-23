//! TypeScript to JavaScript.

use std::path::Path;

use oxc::allocator::Allocator;
use oxc::codegen::{Codegen, CodegenOptions};
use oxc::parser::Parser;
use oxc::semantic::SemanticBuilder;
use oxc::span::SourceType;
use oxc::transformer::{TransformOptions, Transformer};

pub struct JavaScript {
    pub code: String,
    /// For each of its lines where it's from.
    lines: Vec<u32>,
}

impl JavaScript {
    /// The line of the script a line of the code is from. Both count from 1.
    pub fn line(&self, line: u32) -> u32 {
        let at = line.saturating_sub(1) as usize;
        self.lines.get(at).map_or(line, |line| line + 1)
    }
}

/// The longest script, in bytes. Reading one goes as deep as it's nested, so this
/// also limits how much memory that takes.
const LONGEST: usize = 32 * 1024;
const STACK: usize = 512 * 1024 * 1024;

/// Removes the types. Only finds mistakes in the writing, not in the types.
pub fn to_javascript(script: &str) -> Result<JavaScript, String> {
    if script.len() > LONGEST {
        return Err("The script is too long, 32 KB is the most".into());
    }
    // A thread of its own for a stack that's deep enough for any.
    std::thread::scope(|scope| {
        let thread = std::thread::Builder::new().stack_size(STACK);
        let work = thread.spawn_scoped(scope, || strip(script));
        let done = work.map_err(|e| e.to_string())?.join();
        done.map_err(|_| "The script can't be read".to_string())?
    })
}

fn strip(script: &str) -> Result<JavaScript, String> {
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, script, SourceType::ts()).parse();
    if let Some(error) = parsed.diagnostics.first() {
        return Err(place(script, error));
    }
    let mut program = parsed.program;
    let scoping = SemanticBuilder::new()
        .build(&program)
        .semantic
        .into_scoping();
    let options = TransformOptions::default();
    let done = Transformer::new(&allocator, Path::new("script.ts"), &options)
        .build_with_scoping(scoping, &mut program);
    if let Some(error) = done.diagnostics.first() {
        return Err(place(script, error));
    }
    let options = CodegenOptions {
        source_map_path: Some("script.ts".into()),
        ..CodegenOptions::default()
    };
    let built = Codegen::new().with_options(options).build(&program);
    let mut lines = vec![0; built.code.lines().count()];
    for token in built.map.iter().flat_map(|map| map.get_tokens()) {
        // They come in order, and later lines have their own.
        for line in lines.iter_mut().skip(token.get_dst_line() as usize) {
            *line = token.get_src_line();
        }
    }
    Ok(JavaScript {
        lines,
        code: built.code,
    })
}

fn place(script: &str, error: &oxc::diagnostics::OxcDiagnostic) -> String {
    let at = error.labels.as_ref().first();
    at.map_or(error.to_string(), |label| {
        let before = &script.as_bytes()[..(label.offset() as usize).min(script.len())];
        let line = before.iter().filter(|b| **b == b'\n').count() + 1;
        format!("Line {line}: {error}")
    })
}
