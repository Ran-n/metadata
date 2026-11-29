/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/26 23:43:15.440594
+ Revised: 	2026/11/29 20:09:37.992705
*/

//! Which header style each file extension gets, the shebang a script without one receives, and the first line a
//! format needs to keep on top.
//!
//! A language with block comments gets its header in one; a language with only line comments gets a block of them.

/// A header written as line comments, each `open` + text + `close`, between two dashed separators.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Lines {
    pub open: &'static str,
    pub close: &'static str,
}

/// How a header is written in a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Style {
    /// Fields at the top of Python's module docstring.
    Docstring,
    /// One line comment per line.
    Lines(Lines),
    /// One block comment: `open` on its own line, a line per field, `close` on its own line.
    Block { open: &'static str, close: &'static str },
    /// A format with no comments, such as JSON: no header fits in it.
    Uncommented,
}

/// The file types that share one way of writing the header.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FileType {
    /// The extensions, without the dot, in lower case.
    pub extensions: &'static [&'static str],
    pub style: Style,
    /// Added on line 1 when the file has no shebang of its own.
    pub shebang: Option<&'static str>,
    /// The start (in any case) of a first line that must stay first, such as `<?xml`; the header goes after it.
    pub lead: Option<&'static str>,
    /// How metadatos wrote this type's headers, when that isn't `style`: still read, and turned into `style` the
    /// first time the header is updated.
    pub legacy: Option<Lines>,
}

const PYTHON: Option<&str> = Some("#!/usr/bin/env python3");

const fn lines(open: &'static str) -> Style {
    Style::Lines(Lines { open, close: "" })
}

const fn block(open: &'static str, close: &'static str) -> Style {
    Style::Block { open, close }
}

/// metadatos wrote `#` comments for every type it didn't know.
const METADATOS_FALLBACK: Option<Lines> = Some(Lines { open: "#", close: "" });

/// A type metadatos didn't know: comments in their own style, no shebang, nothing kept on top.
const fn plain(extensions: &'static [&'static str], style: Style) -> FileType {
    FileType { extensions, style, shebang: None, lead: None, legacy: METADATOS_FALLBACK }
}

const fn led(extensions: &'static [&'static str], style: Style, lead: &'static str) -> FileType {
    FileType { extensions, style, shebang: None, lead: Some(lead), legacy: METADATOS_FALLBACK }
}

/// A type whose headers metadatos already wrote as they are written now.
const fn same(extensions: &'static [&'static str], style: Style, shebang: Option<&'static str>) -> FileType {
    FileType { extensions, style, shebang, lead: None, legacy: None }
}

const HASH: Style = lines("#");
const SLASH_STAR: Style = block("/*", "*/");
const MARKUP: Style = block("<!--", "-->");

/// Every file type with its own rules, in the order the help lists them.
pub static KNOWN: [FileType; 23] = [
    same(&["py", "pyw"], Style::Docstring, PYTHON),
    plain(&["pyi"], Style::Docstring),
    same(&["sh"], HASH, Some("#!/bin/sh")),
    same(&["bash"], HASH, Some("#!/bin/bash")),
    same(
        &["zsh", "fish", "rb", "pl", "pm", "r", "ex", "exs", "tf", "mk", "cmake", "yaml", "yml", "toml", "cfg", "conf"],
        HASH,
        None,
    ),
    FileType { legacy: Some(Lines { open: "//", close: "" }), ..plain(&["rs"], SLASH_STAR) },
    plain(
        &[
            "c", "h", "cc", "cpp", "cxx", "hh", "hpp", "hxx", "cs", "java", "kt", "kts", "scala", "groovy", "gradle",
            "go", "swift", "dart", "js", "mjs", "cjs", "jsx", "ts", "mts", "cts", "tsx", "zig", "proto", "scss",
            "less", "jsonc", "json5", "sql",
        ],
        SLASH_STAR,
    ),
    led(&["php"], SLASH_STAR, "<?php"),
    led(&["css"], SLASH_STAR, "@charset"),
    FileType { legacy: Some(Lines { open: "[//]: # (", close: " )" }), ..plain(&["md"], MARKUP) },
    led(
        &[
            "html", "htm", "xhtml", "xml", "xsd", "xsl", "xslt", "svg", "xaml", "csproj", "vbproj", "fsproj", "props",
            "targets", "plist", "vue", "svelte",
        ],
        MARKUP,
        "<?xml",
    ),
    plain(&["ps1", "psm1"], block("<#", "#>")),
    plain(&["lua"], block("--[[", "]]")),
    plain(&["hs", "elm"], block("{-", "-}")),
    plain(&["jl"], block("#=", "=#")),
    plain(&["nim"], block("#[", "]#")),
    plain(&["lisp", "scm", "rkt"], block("#|", "|#")),
    plain(&["ini", "iss", "asm", "clj", "cljs", "cljc", "edn", "el"], lines(";")),
    plain(&["tex", "sty", "erl", "hrl"], lines("%")),
    // `::` lines aren't echoed, unlike `REM`, while echo is still on.
    led(&["bat", "cmd"], lines("::"), "@echo off"),
    plain(&["vim"], lines("\"")),
    plain(&["vb", "vbs", "bas"], lines("'")),
    FileType { legacy: None, ..plain(&["json"], Style::Uncommented) },
];

/// The type of any other file: `#` comments, no shebang.
pub static FALLBACK: FileType = same(&[], HASH, None);

/// The type for a file `extension` (without the dot, any case); [`FALLBACK`] when it has none or isn't known.
pub fn for_extension(extension: Option<&str>) -> &'static FileType {
    extension
        .and_then(|ext| KNOWN.iter().find(|known| known.extensions.iter().any(|known| known.eq_ignore_ascii_case(ext))))
        .unwrap_or(&FALLBACK)
}

#[cfg(test)]
mod tests {
    use super::*;

    // `KNOWN` is built at compile time, so these run the builders once more where coverage can see them.
    #[test]
    fn the_builders_fill_in_what_they_leave_out() {
        assert_eq!(lines("%"), Style::Lines(Lines { open: "%", close: "" }));
        assert_eq!(block("#|", "|#"), Style::Block { open: "#|", close: "|#" });
        let expected = FileType { extensions: &["x"], style: HASH, shebang: None, lead: None, legacy: None };
        assert_eq!(same(&["x"], HASH, None), expected);
        assert_eq!(plain(&["x"], HASH).legacy, METADATOS_FALLBACK);
        assert_eq!(led(&["x"], SLASH_STAR, "<?x").lead, Some("<?x"));
    }
}
